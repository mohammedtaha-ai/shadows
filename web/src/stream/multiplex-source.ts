// One physical event connection per tab, carrying every key the tab follows.
// ThreadStream and the recheck hook own logical retries and replay: each key's
// view of this connection behaves like its own EventSource, and a broken
// connection reports `error` to every key so each reconnects from its own cursor.
// Only the replacement of the subscription set is retried here.
import type { QueryClient } from '@tanstack/react-query'
import { ApiError, uncertain } from '@/api/error'
import { BUILT_FOR, replaceSubscriptions, streamsUrl, type StreamFrame, type Subscriptions } from '@/api/streams'
import { capabilities } from '@/api/version'
import type { EventSourceLike } from './thread-stream'

type Target = Subscriptions['subscriptions'][number]
type Kind = Target['kind']
interface Slot { target: Target; listeners: Set<EventTarget> }

const READY_MS = 5_000
// Core pings every 15 s; three missed pings mean the connection is gone.
const SILENCE_MS = 45_000
const MAX_KEYS = 64

const sources = new WeakMap<QueryClient, MultiplexSource>()
const keyOf = (kind: Kind, id: string) => JSON.stringify([kind, id])

/** A key's source: on the tab's shared connection when Core announces `streams`,
 * otherwise the key's own route. Never both for one key. */
export function connectKey(client: QueryClient, kind: Kind, id: string, after: number, legacy: string): EventSourceLike {
  if (!capabilities(client)?.streams) return new EventSource(legacy)
  let source = sources.get(client)
  if (!source) {
    source = new MultiplexSource()
    sources.set(client, source)
  }
  return source.subscribe(kind, id, after)
}

class MultiplexSource {
  private slots = new Map<string, Slot>()
  private generation = 0
  private revision = 0
  private socket?: EventSource
  private handle?: string
  private watchdog?: ReturnType<typeof setTimeout>
  private control?: AbortController
  private dirty = false

  subscribe(kind: Kind, id: string, after: number): EventSourceLike {
    const key = keyOf(kind, id)
    const listener = new EventTarget()
    let slot = this.slots.get(key)
    if (!slot) {
      if (this.slots.size >= MAX_KEYS) {
        queueMicrotask(() => listener.dispatchEvent(new MessageEvent('fatal', { data: 'Too many active views.' })))
        return viewOf(listener, () => {})
      }
      // A fresh generation per subscription, so frames of an earlier one are dropped.
      // This tab is the connection's only reader, so every key is view 0.
      slot = { target: { kind, id, view: 0, generation: ++this.generation, after }, listeners: new Set() }
      this.slots.set(key, slot)
      if (!this.socket) this.open()
      this.schedule()
    }
    const held = slot
    held.listeners.add(listener)
    return viewOf(listener, () => {
      if (!held.listeners.delete(listener) || held.listeners.size > 0 || this.slots.get(key) !== held) return
      this.slots.delete(key)
      if (this.slots.size === 0) this.disconnect()
      else this.schedule()
    })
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
  private broken() {
    const slots = this.slots
    this.slots = new Map()
    this.disconnect()
    for (const { listeners } of slots.values()) {
      for (const listener of listeners) listener.dispatchEvent(new Event('error'))
    }
  }

  private open() {
    const socket = this.socket = new EventSource(streamsUrl())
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
    socket.addEventListener('ping', () => { if (socket === this.socket && this.handle) arm(SILENCE_MS) })
    socket.addEventListener('frame', (event) => {
      if (socket !== this.socket || !this.handle) return
      arm(SILENCE_MS)
      let frame: StreamFrame
      try { frame = JSON.parse(event.data) } catch { return fail() }
      if (!frame || typeof frame.id !== 'string' || !Number.isSafeInteger(frame.generation) || frame.view !== 0) return
      const slot = this.slots.get(keyOf(frame.kind, frame.id))
      if (!slot || slot.target.generation !== frame.generation) return
      // The envelope is parsed once; each key's listeners get Core's original string.
      const failed = typeof frame.event !== 'string' || typeof frame.data !== 'string' || frame.event === 'subscription-error'
      const type = failed ? 'subscription-error' : frame.event
      for (const listener of slot.listeners) listener.dispatchEvent(new MessageEvent(type, { data: frame.data }))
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
      const send = () => replaceSubscriptions(body, control.signal)
      const ack = await send().catch((error: unknown) => {
        if (control.signal.aborted || !uncertain(error)) throw error
        return send()
      })
      if (ack.revision !== body.revision) throw new Error('The subscription acknowledgement names another revision.')
    } catch (error) {
      if (this.control !== control) return
      // A stale revision is resent with the next one; anything else reopens the connection.
      if (error instanceof ApiError && error.problem.kind === 'daemon' && error.problem.status === 409) this.dirty = true
      else this.broken()
    } finally {
      if (this.control === control) {
        this.control = undefined
        if (this.dirty) this.schedule()
      }
    }
  }
}

function viewOf(target: EventTarget, close: () => void): EventSourceLike {
  return { addEventListener: (type, listener) => target.addEventListener(type, listener), close }
}
