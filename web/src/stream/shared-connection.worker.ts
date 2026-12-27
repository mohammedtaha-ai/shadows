// The shared worker: one event connection for every tab of this browser. It keeps the
// open connection and a map from each view to its tab's port and key. It routes frames
// by view and holds no history: Core replays every subscription from its own cursor.
//
// It imports no React, query cache or DOM module. The daemon's origin travels in the
// worker's name, because a worker cannot read what the page set at startup.
import { setDaemonOrigin } from '@/api/daemon-origin'
import { MAX_VIEWS, StreamConnection, streamApi, type FromWorker, type Kind, type ToWorker } from './shared-connection'

const KINDS: readonly string[] = ['thread', 'project', 'recheck', 'environment']

interface Tab {
  port: MessagePort
  views: Map<string, () => void>
}

export class Hub {
  private connection?: StreamConnection
  private tabs = new Set<Tab>()
  /** Never reused while the worker lives, so a late frame cannot reach another tab's key. */
  private nextView = 1

  private readonly connect: (onPing: () => void) => StreamConnection

  constructor(connect: (onPing: () => void) => StreamConnection) {
    this.connect = connect
  }

  /** A tab's silence says nothing: a hidden page has nothing to say, and slow timers. It is
   * dropped when it says bye, or when the browser frees its lock because it is gone. */
  attach(port: MessagePort): void {
    const tab: Tab = { port, views: new Map() }
    this.tabs.add(tab)
    port.onmessage = (event: MessageEvent<ToWorker>) => this.receive(tab, event.data)
  }

  private drop(tab: Tab) {
    this.tabs.delete(tab)
    tab.port.onmessage = null
    for (const remove of tab.views.values()) remove()
    tab.views.clear()
  }

  private post(tab: Tab, message: FromWorker) {
    try { tab.port.postMessage(message) } catch { this.drop(tab) }
  }

  private receive(tab: Tab, message: ToWorker) {
    if (!this.tabs.has(tab) || !message) return
    if (message.type === 'bye') return this.drop(tab)
    if (message.type === 'held') return void navigator.locks.request(message.lock, () => this.drop(tab))
    if (message.type === 'unsubscribe') {
      tab.views.get(message.key)?.()
      tab.views.delete(message.key)
      return
    }
    if (message.type !== 'subscribe') return
    const { key, kind, id, after } = message
    if (typeof key !== 'string' || typeof id !== 'string' || !KINDS.includes(kind) ||
      !Number.isSafeInteger(after) || after < 0 || tab.views.has(key)) return
    this.connection ??= this.connect(() => { for (const other of this.tabs) this.post(other, { type: 'alive' }) })
    if (this.connection.size >= MAX_VIEWS) return this.post(tab, { type: 'error', key })
    const remove = this.connection.add(kind as Kind, id, this.nextView++, after, (event, data) => {
      if (event === 'error') {
        tab.views.delete(key)
        this.post(tab, { type: 'error', key })
      } else this.post(tab, { type: 'frame', key, event, data })
    })
    tab.views.set(key, remove)
  }
}

/** Attaches each tab once the hub is ready, or tells it that the worker did not start: a
 * rejection inside a worker reaches no page by itself. */
export function welcome(start: () => Promise<Hub>): (port: MessagePort) => void {
  let hub: Promise<Hub> | undefined
  return port => {
    void (hub ??= start()).then(ready => ready.attach(port), (error: unknown) => {
      console.error('The event worker did not start.', error)
      port.postMessage({ type: 'failed' } satisfies FromWorker)
    })
  }
}

// A SharedWorkerGlobalScope has this name; a page or a test importing the module does not.
declare const SharedWorkerGlobalScope: (new () => object) | undefined
if (typeof SharedWorkerGlobalScope !== 'undefined' && self instanceof SharedWorkerGlobalScope) {
  const start = async () => {
    const origin = self.name.split('|')[1]
    try { if (origin) setDaemonOrigin(origin) } catch { /* the build's own origin stays */ }
    const [streams, errors] = await Promise.all([import('@/api/streams'), import('@/api/error')])
    const api = streamApi(streams, errors)
    return new Hub(onPing => new StreamConnection(api, onPing))
  }
  const greet = welcome(start)
  ;(self as unknown as { onconnect: (event: MessageEvent) => void }).onconnect = (event) => {
    greet(event.ports[0])
  }
}
