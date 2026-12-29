// One job: the agent behind the voice: its conversation is asked, watched and answered here, so
// a call goes on while the person looks at other pages.
import { listWaitingPermissions } from '@/api/permissions'
import { answerQuestion, readQuestionCard } from '@/api/questions'
import { openSession } from '@/api/sessions'
import {
  listEntries, listOperations, listQueued, queueMessage, sendQueuedNow, stopTurn, type Operation, type ThreadEntry,
} from '@/api/threads'
import { spoken } from '@/app/voice'
import { noteCompanionSend } from '@/desktop'
import { tabId } from '@/stream'

const EVERY_MS = 1_200
/** The most of a reply the voice is given: how it starts and, above all, how it ends. */
const HEAD = 1_500
const TAIL = 3_500

/** What a turn left for the person, in the words the voice reads. */
export type Outcome = Record<string, unknown>

interface Asked {
  request: string
  /** The turn that carries it; null while the message waits for one. */
  turn: string | null
  /** The message as it waits, and the entry it became inside a turn under way. */
  queued: string | null
  entry: string | null
  settle: (outcome: Outcome) => void
}

export interface BehindEvents {
  /** The agent works, or has stopped. */
  working: (working: boolean) => void
  /** What the person did not ask for in this call, or answered on the screen, in words for the voice. */
  news: (text: string) => void
}

export class Behind {
  private readonly thread: string
  private readonly agent: string
  private readonly on: BehindEvents
  private asked: Asked[] = []
  private readonly told = new Set<string>()
  /** Turns that had ended when the call began, and those reported since. */
  private ended: Set<string> | null = null
  private closed = false
  private next: ReturnType<typeof setTimeout> | undefined

  constructor(thread: string, agent: string, on: BehindEvents) {
    this.thread = thread
    this.agent = agent
    this.on = on
    void this.watch()
  }

  close() {
    this.closed = true
    clearTimeout(this.next)
  }

  /** Sends `request` as the person's message; its outcome comes when the turn that took it ends. */
  async ask(request: string): Promise<Outcome> {
    const { current } = await openSession(this.thread)
    await noteCompanionSend(this.thread)
    const queued = await queueMessage(this.thread, crypto.randomUUID(), request, current, { clientTab: tabId() })
    let turn = queued.status === 'started' ? queued.operation_id : null
    let entry: string | null = null
    if (queued.status === 'waiting') {
      // It reaches the work under way; where the CLI cannot take it, it is the next turn's.
      const sent = await sendQueuedNow(this.thread, queued.message.id, crypto.randomUUID()).catch(() => null)
      if (sent?.status === 'started') turn = sent.operation_id
      else if (sent?.status === 'steered') {
        entry = sent.entry_id
        turn = (await this.running())?.id ?? null
      }
    }
    // One turn answers all that was added to it: the earlier requests wait no longer.
    for (const earlier of this.asked.splice(0)) {
      earlier.settle({ note: 'The later request was added to this one. One result will answer both. Say nothing now.' })
    }
    this.on.working(true)
    const message = queued.status === 'waiting' ? queued.message.id : null
    return new Promise(settle => this.asked.push({ request, turn, queued: message, entry, settle }))
  }

  async progress(): Promise<Outcome> {
    const running = await this.running()
    if (running === undefined) return { working: false }
    const mine = (await listEntries(this.thread)).filter(entry => entry.operation_id === running.id)
    const steps = mine.filter(entry => entry.kind === 'ToolCall').map(step)
    const said = mine.filter(entry => entry.kind === 'AgentMessage').at(-1)
    return {
      working: true,
      seconds: Math.round((Date.now() - Date.parse(running.started_at ?? running.created_at)) / 1000),
      steps_done: steps.length,
      latest_steps: steps.slice(-4),
      ...(said === undefined ? {} : { last_words: spoken(said.body).slice(-400) }),
    }
  }

  async stop(): Promise<Outcome> {
    const running = await this.running()
    if (running === undefined) return { note: 'Nothing was running.' }
    await stopTurn(running.id)
    return { stopping: true }
  }

  async choose(questionId: string, choice: string): Promise<Outcome> {
    const card = (await listEntries(this.thread)).map(entry => readQuestionCard(entry.card))
      .find(found => found?.questionId === questionId)
    if (card == null) return { error: 'There is no such question here.' }
    if (card.chosen !== null) return { error: `It was already answered: ${card.options[card.chosen]}` }
    const wanted = choice.trim().toLowerCase()
    const option = card.options.findIndex(label => label.trim().toLowerCase() === wanted)
    if (option < 0) return { error: 'That is not one of the choices.', choices: card.options }
    // The choice is a message to the agent; the turn it starts is reported as news.
    await answerQuestion(card.threadId ?? this.thread, questionId, option, crypto.randomUUID())
    this.on.working(true)
    return { answered: card.options[option] }
  }

  private async running(): Promise<Operation | undefined> {
    return (await listOperations(this.thread)).find(turn => turn.finished_at == null)
  }

  private async watch() {
    try {
      await this.look()
    } catch {
      // The daemon is away for a moment; the next look finds what was missed.
    }
    if (!this.closed) this.next = setTimeout(() => void this.watch(), EVERY_MS)
  }

  private async look() {
    const turns = await listOperations(this.thread)
    if (this.closed) return
    this.ended ??= new Set(turns.filter(turn => turn.finished_at != null).map(turn => turn.id))
    this.on.working(turns.some(turn => turn.finished_at == null) || this.asked.length > 0)
    const over = turns.filter(turn => turn.finished_at != null && !this.ended!.has(turn.id)).reverse()
    if (over.length > 0) {
      const entries = await listEntries(this.thread)
      for (const turn of over) {
        this.ended.add(turn.id)
        this.report(turn, entries.filter(entry => entry.operation_id === turn.id))
      }
    }
    const idle = !turns.some(turn => turn.finished_at == null)
    for (const asked of [...this.asked]) {
      if (asked.turn !== null) await this.collect(asked, asked.turn, turns)
      else if (idle) await this.sendAgain(asked)
    }
    if (idle) return
    for (const permission of await listWaitingPermissions()) {
      if (permission.thread_id !== this.thread || this.told.has(permission.request_id)) continue
      this.told.add(permission.request_id)
      this.on.news(`${this.agent} needs the person's permission to go on: "${permission.title}". They answer with a button on the screen.`)
    }
  }

  /** A turn that was over before the request was known to be in it is never reported again. */
  private async collect(asked: Asked, id: string, turns: readonly Operation[]) {
    const turn = turns.find(one => one.id === id && one.finished_at != null)
    if (turn === undefined || !this.ended!.has(id)) return
    const entries = await listEntries(this.thread)
    this.settle(asked, outcome(turn, entries.filter(entry => entry.operation_id === id)))
  }

  /** No turn runs and none carries the request: a stopped or failed turn does not send what
   * waits, so it is sent from here. */
  private async sendAgain(asked: Asked) {
    const waiting = (await listQueued(this.thread)).some(message => message.id === asked.queued)
    if (this.closed || !this.asked.includes(asked)) return
    if (!waiting) {
      const taken = (await listEntries(this.thread)).findLast(entry => asked.entry !== null ? entry.id === asked.entry
        : entry.kind === 'UserMessage' && entry.body.trim() === asked.request.trim())
      if (taken?.operation_id != null) asked.turn = taken.operation_id
      else this.settle(asked, { error: 'The request was removed before the agent got it.' })
      return
    }
    try {
      const sent = await sendQueuedNow(this.thread, asked.queued!, crypto.randomUUID())
      if (sent.status === 'started') asked.turn = sent.operation_id
      else asked.entry = sent.entry_id
      this.on.working(true)
    } catch (error) {
      // A turn that took the thread meanwhile is followed at the next look.
      if (await this.running() !== undefined) return
      this.settle(asked, { error: `The request could not be sent: ${error instanceof Error ? error.message : 'no reason given'}` })
    }
  }

  private settle(asked: Asked, result: Outcome) {
    if (!this.asked.includes(asked)) return
    this.asked = this.asked.filter(one => one !== asked)
    asked.settle(result)
  }

  private report(turn: Operation, entries: readonly ThreadEntry[]) {
    const result = outcome(turn, entries)
    const mine = this.asked.filter(asked => asked.turn === turn.id || (asked.turn === null &&
      entries.some(entry => entry.kind === 'UserMessage' && entry.body.trim() === asked.request.trim())))
    if (mine.length === 0) {
      return this.on.news(`${this.agent} has finished. Tell the person what came out: ${JSON.stringify(result)}`)
    }
    this.asked = this.asked.filter(asked => !mine.includes(asked))
    for (const asked of mine) asked.settle(result)
  }
}

function step(entry: ThreadEntry): string {
  const { tool, kind, target } = (entry.card ?? {}) as { tool?: string; kind?: string; target?: string }
  return [tool ?? kind, target].filter(Boolean).join(' ')
}

/** Cards that wait for the person's button, as the voice names them. */
const ON_SCREEN: Partial<Record<ThreadEntry['kind'], string>> = {
  PlanView: 'the plan',
  VisionProposal: 'a proposed vision',
  MapProposal: 'a proposed project map',
  StructureProposal: 'a proposed folder structure',
  RoadmapProposal: 'a proposed roadmap',
  DecisionProposal: 'a proposed decision',
  DesignSessionOffer: 'an offer to start a design conversation',
  MockupSaved: 'a new mockup',
}

export function outcome(turn: Operation, entries: readonly ThreadEntry[]): Outcome {
  const reply = spoken(entries.filter(entry => entry.kind === 'AgentMessage').map(entry => entry.body).join('\n\n'))
  const questions = entries.map(entry => readQuestionCard(entry.card)).filter(card => card !== null && card.chosen === null)
    .map(card => ({ question_id: card!.questionId, question: card!.question, choices: card!.options }))
  const shown = [...new Set(entries.flatMap(entry => ON_SCREEN[entry.kind] ?? []))]
  return {
    ...(turn.status_kind === 'Completed' ? {} : {
      not_finished: turn.cancel_requested_at != null ? 'It was stopped.'
        : turn.limit != null ? 'The usage limit of the account is reached.'
        : turn.failure_reason ?? turn.interrupt_reason ?? 'It ended before it was done.',
    }),
    reply: reply.length <= HEAD + TAIL ? reply : `${reply.slice(0, HEAD)} […] ${reply.slice(-TAIL)}`,
    ...(questions.length === 0 ? {} : { questions }),
    ...(shown.length === 0 ? {} : { on_the_screen: shown }),
  }
}
