// Resume from the last applied `seq` so reconnects never apply a durable event twice.
//
// A page hidden for a while holds no connection: the browser allows six
// connections to one host across all its tabs, and each open stream keeps
// one, so a few tabs left open would starve every other request. Hidden past
// a grace period, the stream lets go; shown again, it resumes from the last
// applied `seq`. Shown before the grace ends, nothing happens: a page whose
// visibility flickers would otherwise reconnect and refetch at every flicker.
//
// Plain TypeScript with the EventSource injected, so it is tested without a
// browser; `use-thread-stream.ts` is its React binding. Closing it closes the
// connection and nothing else: a client leaving never cancels work,
// and this module has no way to ask for that.

import type { SessionChoices } from '@/api/sessions'
import {
  type BackgroundTask,
  type DurableEvent,
  FrameError,
  type PlanShowFrame,
  type SlashCommand,
  type SubagentCard,
  type TodoItem,
  type ToolFrame,
  type TurnEnd,
  type UsageFrame,
  parseCaughtUp,
  parseCommands,
  parseDelta,
  parseDurable,
  parseMeta,
  parseOptions,
  parsePlanShow,
  parseSubagent,
  parseTasks,
  parseTodos,
  parseTool,
  parseTurnEnd,
  parseUsage,
} from './frames'

/** A transient frame, handed on as it arrives and not kept here: the
 * harness session's latest context and limits (`usage`), the choices it now
 * offers (`options`), the harness's `/` list (`commands`), or a plan the
 * Planner showed (`plan-show`). */
export type Notice =
  | { type: 'usage'; usage: UsageFrame }
  | { type: 'options'; choices: SessionChoices }
  | { type: 'commands'; commands: readonly SlashCommand[] }
  | { type: 'plan-show'; show: PlanShowFrame }

/** `connecting` until the first `caught-up`; `live` after it; `reconnecting`
 * after a break until the next `caught-up`; `failed` once reconnecting has been
 * given up (see `Options.maxFailures`) or the daemon sent a frame this client
 * cannot read. Only `retry()` leaves `failed`. */
export type Connection = 'connecting' | 'live' | 'reconnecting' | 'failed'

export interface StreamState {
  readonly connection: Connection
  /** The durable replay has ended at least once: history is loaded. */
  readonly caughtUp: boolean
  /** The highest durable `seq` applied. The next connection asks for events after it. */
  readonly lastSeq: number
  /** Streamed text of each running turn, by operation id. Transient: text that
   * streamed while the connection was broken is never resent, so a break
   * clears it, and the turn's durable entry carries the whole reply. */
  readonly streaming: Readonly<Record<string, string>>
  /** The latest operational label of each running turn, by operation id. */
  readonly labels: Readonly<Record<string, string>>
  /** Each running turn's subagent cards as last sent, by card id.
   * Transient, cleared by a break; kept past `turn-end`, since the card's
   * entry is drawn in its place once the entries list holds it. */
  readonly subagents: Readonly<Record<string, SubagentCard>>
  /** The latest `tool` frame of each call of a running turn, by call id.
   * Transient, cleared by a break; kept past `turn-end`: the view drops a frame
   * once the entries list holds its call. */
  readonly tools: Readonly<Record<string, ToolFrame>>
  /** The latest task list of each running turn, by operation id. Cleared by a
   * break; kept past `turn-end` like `tools`. */
  readonly todos: Readonly<Record<string, readonly TodoItem[]>>
  /** The open session's background tasks as the last `tasks` frame sent
   * them, in start order. Cleared by a break; the next `caught-up` resends it. */
  readonly tasks: readonly BackgroundTask[]
  readonly lastTurnEnd: TurnEnd | null
  /** Why the last connection ended, for a person to read. */
  readonly problem: string | null
}

/** The part of the browser's `EventSource` this module uses. */
export interface EventSourceLike {
  addEventListener(type: string, listener: (event: Event) => void): void
  close(): void
}

/** The part of the browser's `document` this module uses. */
export interface PageLike {
  readonly visibilityState: string
  addEventListener(type: 'visibilitychange', listener: () => void): void
  removeEventListener(type: 'visibilitychange', listener: () => void): void
}

export interface Options {
  /** The stream's URL for a connection resuming after `after`. */
  url: (after: number) => string
  /** Opens a connection. Defaults to the browser's `EventSource`. */
  connect?: (url: string) => EventSourceLike
  /** The last `seq` already applied; 0 replays the thread from its start. */
  after?: number
  /** Called once per durable event, in `seq` order, never twice for a `seq`. */
  onDurable?: (event: DurableEvent) => void
  /** Called at each `caught-up`, with the last applied `seq`. */
  onCaughtUp?: (lastSeq: number) => void
  /** Called once per `usage`, `options` or `plan-show` frame. */
  onNotice?: (notice: Notice) => void
  /** Reconnect delay after the n-th consecutive failure: `baseDelayMs * 2^(n-1)`, capped. */
  baseDelayMs?: number
  maxDelayMs?: number
  /** Consecutive failures, without a `caught-up` between them, before giving up. */
  maxFailures?: number
  /** The page whose visibility holds the connection. Defaults to `document`;
   * `null` keeps the connection whatever the page shows. */
  page?: PageLike | null
  /** How long a hidden page keeps its connection before letting it go. */
  hiddenGraceMs?: number
}

/** Everything transient: a break or a hidden page never resends it. */
const CLEARED = { streaming: {}, labels: {}, subagents: {}, tools: {}, todos: {}, tasks: [] } satisfies Partial<StreamState>

export class ThreadStream {
  readonly #options: Required<Omit<Options, 'onDurable' | 'onCaughtUp' | 'onNotice'>> &
    Pick<Options, 'onDurable' | 'onCaughtUp' | 'onNotice'>
  readonly #listeners = new Set<() => void>()
  #state: StreamState
  #source: EventSourceLike | null = null
  #timer: ReturnType<typeof setTimeout> | null = null
  /** A notice of what changed, waiting to be given, and when it is due. */
  #notice: ReturnType<typeof setTimeout> | null = null
  #noticeDue = 0
  /** The end of a hidden page's grace, after which the connection is let go. */
  #grace: ReturnType<typeof setTimeout> | null = null
  #failures = 0
  #wanted = false

  constructor(options: Options) {
    this.#options = {
      connect: (url) => new EventSource(url),
      after: 0,
      baseDelayMs: 500,
      maxDelayMs: 10_000,
      maxFailures: 10,
      page: typeof document === 'undefined' ? null : document,
      hiddenGraceMs: 5_000,
      ...options,
    }
    this.#state = {
      connection: 'connecting',
      caughtUp: false,
      lastSeq: this.#options.after,
      streaming: {},
      labels: {},
      subagents: {},
      tools: {},
      todos: {},
      tasks: [],
      lastTurnEnd: null,
      problem: null,
    }
  }

  /** Opens the stream, or waits until the page is shown. Calling it again
   * after `close()` resumes from `lastSeq`. */
  start(): void {
    this.#endGrace()
    this.#disconnect()
    if (!this.#wanted) this.#options.page?.addEventListener('visibilitychange', this.#onPage)
    this.#wanted = true
    if (this.#hidden()) this.#set({ connection: this.#state.caughtUp ? 'reconnecting' : 'connecting' })
    else this.#open(this.#state.caughtUp ? 'reconnecting' : 'connecting')
  }

  /** Closes the connection and cancels any pending reconnect. Never cancels work. */
  close(): void {
    if (this.#wanted) this.#options.page?.removeEventListener('visibilitychange', this.#onPage)
    this.#wanted = false
    this.#endGrace()
    this.#disconnect()
  }

  #hidden(): boolean {
    return this.#options.page?.visibilityState === 'hidden'
  }

  /** Hidden, the connection is kept for `hiddenGraceMs`, then let go if the
   * page is still hidden. Shown within the grace, nothing changes; shown after
   * it, the stream resumes with a fresh failure budget. A `failed` stream
   * stays failed: only `retry()` leaves it. */
  readonly #onPage = (): void => {
    if (!this.#wanted || this.#state.connection === 'failed') return
    if (this.#hidden()) {
      if (this.#grace !== null) return
      this.#grace = setTimeout(() => {
        this.#grace = null
        if (!this.#wanted || this.#state.connection === 'failed' || !this.#hidden()) return
        this.#disconnect()
        this.#set(CLEARED)
      }, this.#options.hiddenGraceMs)
    } else if (this.#grace !== null) {
      this.#endGrace()
    } else if (this.#source === null && this.#timer === null) {
      this.#failures = 0
      this.#open(this.#state.caughtUp ? 'reconnecting' : 'connecting')
    }
  }

  #endGrace(): void {
    if (this.#grace === null) return
    clearTimeout(this.#grace)
    this.#grace = null
  }

  #disconnect(): void {
    if (this.#timer !== null) {
      clearTimeout(this.#timer)
      this.#timer = null
    }
    this.#source?.close()
    this.#source = null
  }

  /** Leaves `failed` by reconnecting now, with a fresh failure budget. */
  readonly retry = (): void => {
    this.#endGrace()
    this.#disconnect()
    this.#failures = 0
    this.#open(this.#state.caughtUp ? 'reconnecting' : 'connecting')
  }

  readonly getState = (): StreamState => this.#state

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener)
    return () => this.#listeners.delete(listener)
  }

  #open(connection: 'connecting' | 'reconnecting'): void {
    this.#set({ connection })
    const source = this.#options.connect(this.#options.url(this.#state.lastSeq))
    this.#source = source

    // Every handler ignores a source that is no longer current: frames can
    // still be queued on one this module has already closed.
    const on = (type: string, handle: (data: string) => void) => {
      source.addEventListener(type, (event) => {
        if (source !== this.#source) return
        if (!(event instanceof MessageEvent) || typeof event.data !== 'string') {
          this.#fail(`\`${type}\` arrived without text data`)
          return
        }
        try {
          handle(event.data)
        } catch (error) {
          if (!(error instanceof FrameError)) throw error
          this.#fail(error.message)
        }
      })
    }

    on('durable', (data) => this.#durable(parseDurable(data)))
    on('caught-up', (data) => {
      parseCaughtUp(data)
      this.#failures = 0
      this.#set({ connection: 'live', caughtUp: true, problem: null })
      this.#options.onCaughtUp?.(this.#state.lastSeq)
    })
    // Every notice re-renders whoever subscribes, and drawing a long reply is not
    // cheap. What a frame says is kept at once (a durable listener reads it), but
    // subscribers hear of live progress only now and then.
    on('delta', (data) => {
      const { op, text } = parseDelta(data)
      const streaming = this.#state.streaming
      this.#setSoon({ streaming: { ...streaming, [op]: (streaming[op] ?? '') + text } })
    })
    on('turn-end', (data) => {
      const turnEnd = parseTurnEnd(data)
      this.#set({
        streaming: without(this.#state.streaming, turnEnd.op),
        labels: without(this.#state.labels, turnEnd.op),
        lastTurnEnd: turnEnd,
      })
    })
    on('subagent', (data) => {
      const { card } = parseSubagent(data)
      this.#setSoon({ subagents: { ...this.#state.subagents, [card.id]: card } })
    })
    on('tool', (data) => {
      const frame = parseTool(data)
      this.#setSoon({ tools: { ...this.#state.tools, [frame.id]: frame } })
    })
    on('todos', (data) => {
      const { op, entries } = parseTodos(data)
      this.#setSoon({ todos: { ...this.#state.todos, [op]: entries } })
    })
    on('tasks', (data) => this.#set({ tasks: parseTasks(data) }))
    on('meta', (data) => {
      const { op, label } = parseMeta(data)
      this.#setSoon({ labels: { ...this.#state.labels, [op]: label } })
    })
    on('usage', (data) => this.#options.onNotice?.({ type: 'usage', usage: parseUsage(data) }))
    on('options', (data) => {
      this.#options.onNotice?.({ type: 'options', choices: parseOptions(data).choices })
    })
    on('commands', (data) => {
      this.#options.onNotice?.({ type: 'commands', commands: parseCommands(data).commands })
    })
    // Sent live only, never in a replay: receiving it is being live.
    on('plan-show', (data) => {
      this.#options.onNotice?.({ type: 'plan-show', show: parsePlanShow(data) })
    })
    // Transient frames were dropped, durable ones were not: resubscribe from
    // `lastSeq` at once. Not a failure, so no backoff.
    on('lagged', () => {
      this.#disconnect()
      this.#set(CLEARED)
      this.#open('reconnecting')
    })
    // Core could not follow this key on the shared connection; its other keys keep streaming.
    on('subscription-error', () => this.#fail('Could not subscribe to this view.'))
    // The daemon could not read its journal and is ending the stream.
    on('fatal', (data) => this.#lost(`the daemon ended the stream: ${data}`))
    source.addEventListener('error', () => {
      if (source !== this.#source) return
      this.#lost('the connection to the daemon was lost')
    })
  }

  #durable(event: DurableEvent): void {
    if (event.seq <= this.#state.lastSeq) return
    // A replay hands over hundreds of events, each in its own task; telling
    // subscribers of each would draw the whole conversation once per event.
    this.#state = { ...this.#state, lastSeq: event.seq }
    this.#notifyIn(0)
    this.#options.onDurable?.(event)
  }

  /** The connection broke: reconnect from `lastSeq` after a capped backoff,
   * or give up once `maxFailures` breaks came without a `caught-up`. */
  #lost(problem: string): void {
    this.#disconnect()
    this.#failures += 1
    if (this.#failures > this.#options.maxFailures) {
      this.#set({ connection: 'failed', problem, ...CLEARED })
      return
    }
    this.#set({ connection: 'reconnecting', problem, ...CLEARED })
    const delay = Math.min(
      this.#options.baseDelayMs * 2 ** (this.#failures - 1),
      this.#options.maxDelayMs,
    )
    this.#timer = setTimeout(() => {
      this.#timer = null
      this.#open('reconnecting')
    }, delay)
  }

  /** A frame this client cannot read. Reconnecting would read it again, so stop. */
  #fail(problem: string): void {
    this.#disconnect()
    this.#set({ connection: 'failed', problem, ...CLEARED })
  }

  #set(patch: Partial<StreamState>): void {
    this.#state = { ...this.#state, ...patch }
    this.#notify()
  }

  /** Live progress: the longer the reply so far, the further apart its notices. */
  #setSoon(patch: Partial<StreamState>): void {
    this.#state = { ...this.#state, ...patch }
    const longest = Math.max(0, ...Object.values(this.#state.streaming).map(text => text.length))
    this.#notifyIn(Math.min(250, Math.max(50, longest / 150)))
  }

  #notifyIn(ms: number): void {
    const due = Date.now() + ms
    if (this.#notice !== null) {
      if (this.#noticeDue <= due) return
      clearTimeout(this.#notice)
    }
    this.#noticeDue = due
    this.#notice = setTimeout(() => this.#notify(), ms)
  }

  /** Also delivers a pending notice: the state it announces is this one. */
  #notify(): void {
    if (this.#notice !== null) {
      clearTimeout(this.#notice)
      this.#notice = null
    }
    for (const listener of this.#listeners) listener()
  }
}

function without(record: Readonly<Record<string, string>>, key: string): Record<string, string> {
  const rest = { ...record }
  delete rest[key]
  return rest
}
