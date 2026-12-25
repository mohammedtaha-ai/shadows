import type { QueryClient } from '@tanstack/react-query'
import { projectEventsUrl } from '@/api/projects'
import { subscribeUrl } from '@/api/threads'
import { connectKey, freeWhileHidden } from './multiplex-source'
import type { DurableEvent } from './frames'
import { ThreadStream, type Notice, type PageLike, type StreamState } from './thread-stream'

export interface StreamSubscriber {
  onDurable?: (event: DurableEvent, live: boolean, state: StreamState) => void
  onNotice?: (notice: Notice) => void
  onCaughtUp?: () => void
  onState?: (state: StreamState) => void
}

const reconnected=new Set<()=>void>()
export function onReconnected(listener:()=>void){
  reconnected.add(listener)
  return ()=>{reconnected.delete(listener)}
}

interface Channel {
  stream: ThreadStream
  subscribers: Set<StreamSubscriber>
}

/** A project is followed behind a hidden page too, where that is free: its tab says what waits, and a person
 * who works in another window is told there. */
function alsoHidden(client: QueryClient): PageLike {
  return {
    get visibilityState() { return freeWhileHidden(client) ? 'visible' : document.visibilityState },
    addEventListener: (type, listener) => document.addEventListener(type, listener),
    removeEventListener: (type, listener) => document.removeEventListener(type, listener),
  }
}

// Cache scopes also isolate independent clients representing separate tabs.
const channels = new WeakMap<QueryClient, Map<string, Channel>>()

function subscribe(
  client: QueryClient, kind: 'thread' | 'project', id: string, route: (after: number) => string,
  subscriber: StreamSubscriber,
): () => void {
  const key = `${kind}:${id}`
  let scope = channels.get(client)
  if (!scope) { scope = new Map(); channels.set(client, scope) }
  let channel = scope.get(key)
  const first = channel === undefined
  if (!channel) {
    const subscribers = new Set<StreamSubscriber>()
    // ThreadStream builds the URL from its cursor just before connecting; the shared
    // connection needs that same cursor for this key's subscription.
    let after = 0
    const stream = new ThreadStream({
      ...(kind === 'project' && typeof document !== 'undefined' ? { page: alsoHidden(client) } : {}),
      url: cursor => { after = cursor; return route(cursor) },
      connect: legacy => connectKey(client, kind, id, after, legacy),
      onDurable: event => {
        const state = stream.getState()
        for (const listener of subscribers) listener.onDurable?.(event, state.connection === 'live', state)
      },
      onNotice: notice => { for (const listener of subscribers) listener.onNotice?.(notice) },
      onCaughtUp: () => { for (const listener of subscribers) listener.onCaughtUp?.() },
    })
    let recovering=false
    stream.subscribe(() => {
      const {connection}=stream.getState()
      if(connection==='reconnecting'||connection==='failed')recovering=true
      if(connection==='live' && recovering){
        recovering=false
        for(const listener of reconnected)listener()
      }
      for (const listener of subscribers) listener.onState?.(stream.getState())
    })
    channel = { stream, subscribers }
    scope.set(key, channel)
  }
  const held = channel
  held.subscribers.add(subscriber)
  subscriber.onState?.(held.stream.getState())
  if (first) held.stream.start()
  // A late watcher still needs to reconcile its initial read with the live feed.
  else if (held.stream.getState().connection === 'live') subscriber.onCaughtUp?.()
  return () => {
    if (!held.subscribers.delete(subscriber)) return
    if (held.subscribers.size === 0) {
      held.stream.close()
      // A later subscriber may already hold a fresh channel under this key.
      if (scope.get(key) === held) scope.delete(key)
    }
  }
}

export function subscribeThreadStream(client: QueryClient, threadId: string, subscriber: StreamSubscriber): () => void {
  return subscribe(client, 'thread', threadId, after => subscribeUrl(threadId, after), subscriber)
}

export function subscribeProjectStream(client: QueryClient, projectId: string, subscriber: StreamSubscriber): () => void {
  return subscribe(client, 'project', projectId, after => projectEventsUrl(projectId, after), subscriber)
}

/** Begins again with every project whose stream gave up; for a caller who heard from the daemon since. */
export function retryProjectStreams(client: QueryClient): void {
  for (const [key, { stream }] of channels.get(client) ?? []) {
    if (key.startsWith('project:') && stream.getState().connection === 'failed') stream.retry()
  }
}

/** A render can be abandoned: only subscribing acquires a connection. */
export function threadBinding(client: QueryClient, threadId: string) {
  let state: StreamState = {
    connection: 'connecting', caughtUp: false, lastSeq: 0,
    streaming: {}, labels: {}, subagents: {}, tools: {}, todos: {}, tasks: [], lastTurnEnd: null, problem: null,
  }
  const durable = new Set<NonNullable<StreamSubscriber['onDurable']>>()
  const notices = new Set<NonNullable<StreamSubscriber['onNotice']>>()
  return {
    durable, notices,
    getState: () => state,
    retry: () => channels.get(client)?.get(`thread:${threadId}`)?.stream.retry(),
    subscribe: (changed: () => void) => subscribeThreadStream(client, threadId, {
      onState: next => { state = next; changed() },
      onDurable: (event, live, current) => { for (const listener of durable) listener(event, live, current) },
      onNotice: notice => { for (const listener of notices) listener(notice) },
    }),
  }
}
