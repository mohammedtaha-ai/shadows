// How a key reaches Core's multiplexed stream. A browser that has a SharedWorker shares
// one connection among all its tabs through the worker; otherwise, or when the worker
// does not start, this tab keeps its own connection. ThreadStream and the recheck hook
// own logical retries and replay: each key behaves like its own EventSource, and a broken
// connection reports `error` to every key so each reconnects from its own cursor.
import type { QueryClient } from '@tanstack/react-query'
import { daemonOrigin } from '@/api/daemon-origin'
import * as errors from '@/api/error'
import * as streams from '@/api/streams'
import { capabilities } from '@/api/version'
import { capabilities as desktop } from '@/desktop/capabilities'
import { MAX_KEYS, PortClient, StreamConnection, streamApi, viewOf, type Kind } from './shared-connection'
import type { EventSourceLike } from './thread-stream'

interface Transport { subscribe(kind: Kind, id: string, after: number): EventSourceLike }
interface Slot { listeners: Set<EventTarget>; remove: () => void }

const transports = new WeakMap<QueryClient, Transport>()
const keyOf = (kind: Kind, id: string) => JSON.stringify([kind, id])

/** A key's source: on the shared connection when Core announces `streams`, otherwise the
 * key's own route. Never both for one key. */
export function connectKey(client: QueryClient, kind: Kind, id: string, after: number, legacy: string): EventSourceLike {
  if (!capabilities(client)?.streams) return new EventSource(legacy)
  let transport = transports.get(client)
  if (!transport) transports.set(client, transport = new Chosen())
  return transport.subscribe(kind, id, after)
}

/** The worker while it runs, this tab's own connection from the first sign that it cannot. */
class Chosen implements Transport {
  private own?: OwnConnection
  private shared?: PortClient

  constructor() {
    this.join()
    globalThis.addEventListener?.('pagehide', () => this.shared?.bye())
    // Back from the browser's page cache: what was open before is not heard any more.
    globalThis.addEventListener?.('pageshow', event => {
      if (!(event as PageTransitionEvent).persisted) return
      this.own?.restart()
      const gone = this.shared
      if (!gone) return
      // The worker forgot this tab at pagehide: join it again, then let each key subscribe anew.
      this.shared = undefined
      this.join()
      gone.fail()
    })
  }

  private join() {
    const worker = startWorker()
    if (!worker) return
    const failed = () => {
      if (this.shared !== shared) return
      // Its keys reconnect, and now find this tab's own connection.
      this.own ??= new OwnConnection()
      this.shared = undefined
      shared.fail()
    }
    const shared = this.shared = new PortClient(worker.port, failed)
    // Its script did not load; `failed` over the port is a module it loads later that did not.
    worker.addEventListener('error', failed)
  }

  subscribe(kind: Kind, id: string, after: number): EventSourceLike {
    return (this.shared ?? (this.own ??= new OwnConnection())).subscribe(kind, id, after)
  }
}

function startWorker(): SharedWorker | undefined {
  // The desktop is one page, with nobody to share with, and its web view does not start a shared
  // worker from the app's own files, nor say so.
  if (typeof SharedWorker === 'undefined' || desktop.localCore) return undefined
  // Without Web Locks (a plain http address other than this machine's) the worker could not
  // learn that a tab is gone.
  if (!globalThis.navigator?.locks) return undefined
  try {
    // The name carries the daemon origin the page was configured with.
    return new SharedWorker(new URL('./shared-connection.worker.ts', import.meta.url),
      { type: 'module', name: `shadows-events|${daemonOrigin()}` })
  } catch {
    return undefined
  }
}

/** This tab's own connection, one key per (kind, id), all of them view 0. */
class OwnConnection implements Transport {
  private slots = new Map<string, Slot>()
  private connection = new StreamConnection(streamApi(streams, errors))

  restart(): void {
    this.connection.broken()
  }

  subscribe(kind: Kind, id: string, after: number): EventSourceLike {
    const key = keyOf(kind, id)
    const listener = new EventTarget()
    let slot = this.slots.get(key)
    if (!slot) {
      if (this.slots.size >= MAX_KEYS) {
        queueMicrotask(() => listener.dispatchEvent(new MessageEvent('fatal', { data: 'Too many active views.' })))
        return viewOf(listener, () => {})
      }
      const listeners = new Set<EventTarget>()
      const made: Slot = slot = {
        listeners,
        remove: this.connection.add(kind, id, 0, after, (event, data) => {
          if (event === 'error') {
            // The connection forgot every key; each reconnects with a new subscription.
            if (this.slots.get(key) === made) this.slots.delete(key)
            for (const target of listeners) target.dispatchEvent(new Event('error'))
          } else for (const target of listeners) target.dispatchEvent(new MessageEvent(event, { data }))
        }),
      }
      this.slots.set(key, slot)
    }
    const held = slot
    held.listeners.add(listener)
    return viewOf(listener, () => {
      if (!held.listeners.delete(listener) || held.listeners.size > 0 || this.slots.get(key) !== held) return
      this.slots.delete(key)
      held.remove()
    })
  }
}
