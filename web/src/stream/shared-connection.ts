// The event connection's two halves, free of React, the query cache and the DOM so a
// SharedWorker can load them.
//
// StreamConnection is the one reader of Core's multiplexed stream: open, `ready` check,
// watchdog, one replacement in flight at a time. The worker and a tab's own fallback both
// use it. PortClient is a tab's side of the worker: an EventSourceLike per key over a port.
//
// Core replays every subscription from its own cursor, so nothing here keeps history.
import { BUILT_FOR } from '@/api/protocols.generated'
import type { StreamFrame, Subscriptions } from '@/api/streams'
import type { EventSourceLike } from './thread-stream'

type Target = Subscriptions['subscriptions'][number]
export type Kind = Target['kind']
/** What a subscription hears: Core's event name and its original data string, or `error`. */
export type Sink = (event: string, data: string) => void

const READY_MS = 5_000
// Core pings every 15 s; three missed pings mean the connection is gone.
const SILENCE_MS = 45_000
export const MAX_KEYS = 64
/** Core's limit for one connection. */
export const MAX_VIEWS = 256

/** The daemon's calls this file needs, so it never imports the API client itself. */
export interface StreamApi {
  url: string
  replace(body: Subscriptions, signal: AbortSignal): Promise<{ revision: number }>
  /** A stale revision: resend with the next one. */
  stale(error: unknown): boolean
  /** An answer lost on the way: ask again once with the same body. */
  lost(error: unknown): boolean
}

export function streamApi(streams: typeof import('@/api/streams'), errors: typeof import('@/api/error')): StreamApi {
  return {
    url: streams.streamsUrl(),
    replace: streams.replaceSubscriptions,
    stale: error => error instanceof errors.ApiError && error.problem.kind === 'daemon' && error.problem.status === 409,
    lost: errors.uncertain,
  }
}

interface Slot { target: Target; sink: Sink }
const slotKey = (kind: Kind, id: string, view: number) => JSON.stringify([kind, id, view])

export class StreamConnection {
  private slots = new Map<string, Slot>()
  private generation = 0
  private revision = 0
  private socket?: EventSource
  private handle?: string
  private watchdog?: ReturnType<typeof setTimeout>
  private control?: AbortController
  private dirty = false

  private readonly api: StreamApi
  private readonly onPing?: () => void

  constructor(api: StreamApi, onPing?: () => void) {
    this.api = api
    this.onPing = onPing
  }

  get size(): number {
    return this.slots.size
  }

  /** Adds one subscription and returns its removal. A frame of an earlier generation is dropped. */
  add(kind: Kind, id: string, view: number, after: number, sink: Sink): () => void {
    const key = slotKey(kind, id, view)
    const slot: Slot = { target: { kind, id, view, generation: ++this.generation, after }, sink }
    this.slots.set(key, slot)
    if (!this.socket) this.open()
    this.schedule()
    return () => {
      if (this.slots.get(key) !== slot) return
      this.slots.delete(key)
      if (this.slots.size === 0) this.disconnect()
      else this.schedule()
    }
  }

  private disconnect() {
    clearTimeout(this.watchdog)
    this.socket?.close()
    this.socket = undefined
    this.handle = undefined
    this.control?.abort()
    this.control = undefined
    this.dirty = false
    this.revision = 0
  }

  /** Drops the connection and tells every key, which reconnects from its own cursor. */
  broken() {
    const slots = this.slots
    this.slots = new Map()
    this.disconnect()
    for (const { sink } of slots.values()) sink('error', '')
  }

  private open() {
    const socket = this.socket = new EventSource(this.api.url)
    const fail = () => { if (socket === this.socket) this.broken() }
    const arm = (ms: number) => {
      clearTimeout(this.watchdog)
      this.watchdog = setTimeout(fail, ms)
    }
    arm(READY_MS)
    socket.addEventListener('error', fail)
    socket.addEventListener('ready', (event) => {
      if (socket !== this.socket) return
      let ready: { version?: unknown; connection_id?: unknown }
      try { ready = JSON.parse(event.data) } catch { return fail() }
      const handle = ready?.connection_id
      if (this.handle || ready?.version !== BUILT_FOR.streams || typeof handle !== 'string' || !handle) return fail()
      this.handle = handle
      arm(SILENCE_MS)
      this.schedule()
    })
    socket.addEventListener('ping', () => {
      if (socket !== this.socket || !this.handle) return
      arm(SILENCE_MS)
      this.onPing?.()
    })
    socket.addEventListener('frame', (event) => {
      if (socket !== this.socket || !this.handle) return
      arm(SILENCE_MS)
      let frame: StreamFrame
      try { frame = JSON.parse(event.data) } catch { return fail() }
      if (!frame || typeof frame.id !== 'string' || !Number.isSafeInteger(frame.generation) || !Number.isSafeInteger(frame.view)) return
      const slot = this.slots.get(slotKey(frame.kind, frame.id, frame.view))
      if (!slot || slot.target.generation !== frame.generation) return
      // The envelope is parsed once; each key gets Core's original string.
      const failed = typeof frame.event !== 'string' || typeof frame.data !== 'string' || frame.event === 'subscription-error'
      slot.sink(failed ? 'subscription-error' : frame.event, frame.data)
    })
  }

  /** Key changes in one task are sent as one replacement. */
  private schedule() {
    this.dirty = true
    queueMicrotask(() => void this.flush())
  }

  /** One replacement in flight at a time; a change meanwhile is sent after it. */
  private async flush() {
    if (!this.handle || this.control || !this.dirty) return
    this.dirty = false
    const control = this.control = new AbortController()
    const body: Subscriptions = {
      connection_id: this.handle,
      revision: ++this.revision,
      subscriptions: Array.from(this.slots.values(), (slot) => slot.target),
    }
    try {
      // A lost answer is asked again once with the same body: an identical replay is idempotent.
      const send = () => this.api.replace(body, control.signal)
      const ack = await send().catch((error: unknown) => {
        if (control.signal.aborted || !this.api.lost(error)) throw error
        return send()
      })
      if (ack.revision !== body.revision) throw new Error('The subscription acknowledgement names another revision.')
    } catch (error) {
      if (this.control !== control) return
      // A stale revision is resent with the next one; anything else reopens the connection.
      if (this.api.stale(error)) this.dirty = true
      else this.broken()
    } finally {
      if (this.control === control) {
        this.control = undefined
        if (this.dirty) this.schedule()
      }
    }
  }
}

export type ToWorker =
  | { type: 'subscribe'; key: string; kind: Kind; id: string; after: number }
  | { type: 'unsubscribe'; key: string }
  | { type: 'bye' }
  /** The tab holds this Web Lock for as long as it lives. */
  | { type: 'held'; lock: string }
export type FromWorker =
  | { type: 'frame'; key: string; event: string; data: string }
  | { type: 'error'; key: string }
  | { type: 'alive' }
  /** The worker could not start, and never will for this tab. */
  | { type: 'failed' }

const keyOf = (kind: Kind, id: string) => JSON.stringify([kind, id])

/** A tab's side of the worker: each key hears its frames as an EventSource would. */
export class PortClient {
  private keys = new Map<string, Map<object, EventTarget>>()
  private watchdog?: ReturnType<typeof setTimeout>

  private readonly port: MessagePort

  private readonly onFailed?: () => void
  private leave = () => {}

  constructor(port: MessagePort, onFailed?: () => void) {
    this.port = port
    this.onFailed = onFailed
    port.onmessage = (event: MessageEvent<FromWorker>) => this.receive(event.data)
    // The browser frees the lock however this page ends, a crash included; the worker waits for it.
    const lock = `shadows-tab-${crypto.randomUUID()}`
    const left = new Promise<void>(resolve => { this.leave = resolve })
    navigator.locks.request(lock, () => {
      this.send({ type: 'held', lock })
      return left
    }).catch(() => this.onFailed?.())
  }

  subscribe(kind: Kind, id: string, after: number): EventSourceLike {
    const key = keyOf(kind, id)
    const listener = new EventTarget()
    const token = {}
    let holders = this.keys.get(key)
    if (!holders) {
      if (this.keys.size >= MAX_KEYS) {
        queueMicrotask(() => listener.dispatchEvent(new MessageEvent('fatal', { data: 'Too many active views.' })))
        return viewOf(listener, () => {})
      }
      holders = new Map()
      this.keys.set(key, holders)
      this.send({ type: 'subscribe', key, kind, id, after })
      if (this.keys.size === 1) this.arm()
    }
    const held = holders
    held.set(token, listener)
    return viewOf(listener, () => {
      if (!held.delete(token) || held.size > 0 || this.keys.get(key) !== held) return
      this.keys.delete(key)
      this.send({ type: 'unsubscribe', key })
      if (this.keys.size === 0) this.stop()
    })
  }

  /** Releases every view of this tab at once, as when the page goes away. The keys are
   * remembered, so `fail` can tell them if the page comes back. */
  bye(): void {
    this.send({ type: 'bye' })
    this.leave()
    this.stop()
  }

  /** Reports error to every key, each of which reconnects from its own cursor. */
  fail(): void {
    const keys = this.keys
    this.keys = new Map()
    this.stop()
    for (const key of keys.keys()) this.send({ type: 'unsubscribe', key })
    for (const holders of keys.values()) for (const listener of holders.values()) listener.dispatchEvent(new Event('error'))
  }

  private send(message: ToWorker) {
    try { this.port.postMessage(message) } catch { /* a closed port is found by the watchdog */ }
  }

  private stop() {
    clearTimeout(this.watchdog)
  }

  /** Nothing from the worker for 45 s counts as a broken connection. */
  private arm() {
    clearTimeout(this.watchdog)
    this.watchdog = setTimeout(() => this.fail(), SILENCE_MS)
  }

  private receive(message: FromWorker) {
    if (message?.type === 'failed') return this.onFailed?.()
    if (!message || this.keys.size === 0) return
    this.arm()
    if (message.type === 'alive') return
    const holders = this.keys.get(message.key)
    if (!holders) return
    if (message.type === 'error') {
      this.keys.delete(message.key)
      if (this.keys.size === 0) this.stop()
      for (const listener of holders.values()) listener.dispatchEvent(new Event('error'))
    } else if (message.type === 'frame') {
      for (const listener of holders.values()) listener.dispatchEvent(new MessageEvent(message.event, { data: message.data }))
    }
  }
}

export function viewOf(target: EventTarget, close: () => void): EventSourceLike {
  return { addEventListener: (type, listener) => target.addEventListener(type, listener), close }
}
