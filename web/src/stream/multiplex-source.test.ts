// @vitest-environment happy-dom
import { QueryClient } from '@tanstack/react-query'
import { afterEach, expect, it, vi } from 'vitest'
import type { Subscriptions } from '@/api/streams'
import { versionQuery } from '@/api/version'
import { FakeSource } from '@/test/fake-event-source'
import { connectKey } from './multiplex-source'
import { subscribeProjectStream, subscribeThreadStream } from './thread-registry'
import type { Notice } from './thread-stream'

afterEach(() => {
  vi.unstubAllGlobals()
  vi.useRealTimers()
})

async function setup({ streams = true, loseFirstAnswer = false } = {}) {
  const cache = new QueryClient()
  await cache.fetchQuery({ ...versionQuery, queryFn: async () => ({ kind: 'ok' as const, streams }) })
  vi.useFakeTimers()
  const sockets: FakeSource[] = []
  const requests: Subscriptions[] = []
  vi.stubGlobal('EventSource', class extends FakeSource {
    constructor(url: string) {
      super(url)
      sockets.push(this)
    }
  })
  vi.stubGlobal('fetch', async (request: Request) => {
    const body = await request.json() as Subscriptions
    requests.push(body)
    if (loseFirstAnswer && requests.length === 1) throw new TypeError('connection lost')
    return Response.json({ revision: body.revision })
  })
  const ready = async (i = 0) => {
    sockets[i].emit('ready', JSON.stringify({ connection_id: `id${i}`, version: 2 }))
    await vi.advanceTimersByTimeAsync(5)
  }
  return { cache, sockets, requests, ready }
}

it('one tab, many keys, one socket; lost control answer repeats the same desired set', async () => {
  const { cache, sockets, requests, ready } = await setup({ loseFirstAnswer: true })
  const close = [
    subscribeThreadStream(cache, 'a', {}),
    subscribeProjectStream(cache, 'a', {}),
    subscribeThreadStream(cache, 'dock1', {}),
    subscribeThreadStream(cache, 'dock2', {}),
  ]
  const check = connectKey(cache, 'recheck', 'run', 0, 'legacy')
  expect(sockets).toHaveLength(1)
  await ready()
  expect(requests[0].subscriptions).toHaveLength(5)
  expect(requests[1]).toEqual(requests[0])
  close.forEach(fn => fn())
  check.close()
  expect(sockets[0].closed).toBe(true)
})

it('core restart resubscribes every key from its cursor and ignores stale frames', async () => {
  const { cache, sockets, requests, ready } = await setup()
  const seq: number[] = []
  const close = subscribeThreadStream(cache, 'a', { onDurable: e => seq.push(e.seq) })
  await ready()
  const emit = (i: number, generation: number, n: number, view = 0) => sockets[i].emit('frame', JSON.stringify({
    kind: 'thread', id: 'a', view, generation, event: 'durable',
    data: JSON.stringify({ seq: n, kind: 'ThreadEntryAppended', operation_id: null, thread_id: 'a', payload: { ordinal: n } }),
  }))
  const gen = requests[0].subscriptions[0].generation
  expect(requests[0].subscriptions[0].view).toBe(0)
  emit(0, gen, 4, 1)
  emit(0, gen, 5)
  sockets[0].fail()
  await vi.advanceTimersByTimeAsync(501)
  await ready(1)
  const next = requests.at(-1)!
  expect(next.connection_id).toBe('id1')
  expect(next.subscriptions[0].after).toBe(5)
  emit(1, gen, 6)
  expect(seq).toEqual([5])
  emit(1, next.subscriptions[0].generation, 6)
  emit(1, next.subscriptions[0].generation, 6)
  expect(seq).toEqual([5, 6])
  close()
})

it('one malformed key leaves the others live', async () => {
  const { cache, sockets, requests, ready } = await setup()
  const state = vi.fn(), peer = vi.fn()
  const close = subscribeThreadStream(cache, 'a', { onState: state })
  const other = subscribeThreadStream(cache, 'b', { onCaughtUp: peer })
  await ready()
  const [first, second] = requests[0].subscriptions
  sockets[0].emit('frame', JSON.stringify({ ...first, event: 'subscription-error', data: 'SUBSCRIPTION_FAILED' }))
  sockets[0].emit('frame', JSON.stringify({ ...second, event: 'caught-up', data: '{"seq":0}' }))
  expect(state.mock.lastCall?.[0].connection).toBe('failed')
  expect(peer).toHaveBeenCalledOnce()
  expect(sockets[0].closed).toBe(false)
  close()
  other()
})

it('a tab-targeted plan-show reaches its thread unchanged', async () => {
  const { cache, sockets, requests, ready } = await setup()
  const notices: Notice[] = []
  const close = subscribeThreadStream(cache, 'a', { onNotice: n => notices.push(n) })
  await ready()
  const show = { thread_id: 'a', target_tab: 'tab-9', workflow_id: 'w1', version: 2, task_number: null, place: 'side' }
  sockets[0].emit('frame', JSON.stringify({ ...requests[0].subscriptions[0], event: 'plan-show', data: JSON.stringify(show) }))
  expect(notices).toEqual([{
    type: 'plan-show',
    show: { threadId: 'a', targetTab: 'tab-9', workflowId: 'w1', version: 2, taskNumber: null, place: 'side' },
  }])
  close()
})

it('no shared stream version uses the per-key routes', async () => {
  const { cache, sockets } = await setup({ streams: false })
  const close = subscribeThreadStream(cache, 't', {})
  expect(sockets).toHaveLength(1)
  expect(sockets[0].url).toContain('/api/subscribe?')
  close()
})

/** A worker the test speaks for: what each tab asked of it. */
function stubWorker() {
  const asked: { type: string; kind?: string; id?: string }[] = []
  vi.stubGlobal('SharedWorker', class extends EventTarget {
    port = { onmessage: null, postMessage: (message: { type: string }) => { asked.push(message) } }
  })
  return asked
}

it("follows a project while the page is hidden when all tabs share one connection, and lets a conversation go", async () => {
  const { cache } = await setup()
  const asked = stubWorker()
  const project = subscribeProjectStream(cache, 'p', {})
  const thread = subscribeThreadStream(cache, 't', {})
  const visibility = vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('hidden')
  try {
    document.dispatchEvent(new Event('visibilitychange'))
    await vi.advanceTimersByTimeAsync(5_000)
    expect(asked.filter(message => message.type === 'unsubscribe')).toEqual([{ type: 'unsubscribe', key: '["thread","t"]' }])
    // A tab opened in the background learns too.
    const later = subscribeProjectStream(cache, 'q', {})
    expect(asked.at(-1)).toMatchObject({ type: 'subscribe', kind: 'project', id: 'q' })
    later()
  } finally {
    visibility.mockRestore()
    project()
    thread()
  }
})

it('lets a project go too when the hidden page would keep a connection of its own', async () => {
  const { cache, sockets, ready } = await setup()
  const close = subscribeProjectStream(cache, 'p', {})
  await ready()
  const visibility = vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('hidden')
  try {
    document.dispatchEvent(new Event('visibilitychange'))
    await vi.advanceTimersByTimeAsync(5_000)
    expect(sockets[0].closed).toBe(true)
  } finally {
    visibility.mockRestore()
    close()
  }
})

it('hidden for 5 s releases the connection', async () => {
  const { cache, sockets, ready } = await setup()
  const close = subscribeThreadStream(cache, 'a', {})
  await ready()
  const visibility = vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('hidden')
  try {
    document.dispatchEvent(new Event('visibilitychange'))
    await vi.advanceTimersByTimeAsync(4_999)
    expect(sockets[0].closed).toBe(false)
    await vi.advanceTimersByTimeAsync(1)
    expect(sockets[0].closed).toBe(true)
  } finally {
    visibility.mockRestore()
    close()
  }
})

it('no SharedWorker uses the tab\'s own connection', async () => {
  const { cache, sockets, requests, ready } = await setup()
  expect(typeof SharedWorker).toBe('undefined')
  const close = subscribeThreadStream(cache, 'a', {})
  expect(sockets).toHaveLength(1)
  await ready()
  expect(requests[0].subscriptions[0].view).toBe(0)
  close()
})

it('a worker that fails to start falls back once and never uses both for one key', async () => {
  const { cache, sockets, requests, ready } = await setup()
  const workers: (EventTarget & { port: MessagePort })[] = []
  const posted: unknown[] = []
  vi.stubGlobal('SharedWorker', class extends EventTarget {
    port = { postMessage: (message: unknown) => posted.push(message), onmessage: null } as unknown as MessagePort
    constructor() {
      super()
      workers.push(this)
    }
  })
  const errors: string[] = []
  const reconnect = () => {
    const source = connectKey(cache, 'thread', 'a', 0, 'legacy')
    source.addEventListener('error', () => { errors.push('error'); source.close(); reconnect() })
  }
  reconnect()
  expect(sockets).toHaveLength(0)
  expect(posted).toHaveLength(1)
  workers[0].dispatchEvent(new Event('error'))
  await vi.advanceTimersByTimeAsync(5)
  expect(errors).toEqual(['error'])
  expect(sockets).toHaveLength(1)
  await ready()
  expect(requests[0].subscriptions).toHaveLength(1)
  expect(posted.filter(message => (message as { type: string }).type === 'subscribe')).toHaveLength(1)
  workers[0].dispatchEvent(new Event('error'))
  expect(sockets).toHaveLength(1)
})
