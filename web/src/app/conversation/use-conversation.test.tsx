// @vitest-environment happy-dom
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { StrictMode, act, useEffect } from 'react'
import { type Root, createRoot } from 'react-dom/client'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { historyKey, threadOperationsKey, type History, type ThreadEntry } from '@/api/threads'
import { entryPageOf } from '@/test/fake-daemon'
import { FakeSource } from '@/test/fake-event-source'
import { entryOfKind } from '@/test/contract-fixtures'
import { waitingPermissionsQuery } from '@/api/permissions'
import type { ActivityVisual } from './activity-visual'
import { useActivityVisual } from './use-activity-visual'
import { useConversation } from './use-conversation'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let sources: FakeSource[] = []
let root: Root | null = null
let shown: string | undefined

function Probe() {
  const text = useConversation('t1').reply?.tail
  // An effect after every commit, as `messages.tsx` keeps the list scrolled.
  useEffect(() => {
    shown = text
  })
  return null
}

beforeEach(() => {
  sources = []
  shown = undefined
  vi.stubGlobal('fetch', () => new Promise(() => {}))
  vi.stubGlobal(
    'EventSource',
    class extends FakeSource {
      constructor(url: string) {
        super(url)
        sources.push(this)
      }
    },
  )
})

afterEach(() => {
  act(() => root?.unmount())
  root = null
  vi.unstubAllGlobals()
})

describe('useConversation', () => {
  it.each([
    ['WorkflowDraftStarted', true], ['WorkflowEdited', true], ['WorkflowFrozen', true],
    ['PlanArchived', true], ['PlanUnarchived', true],
  ] as const)('pins conversation refresh for %s', async (kind, refreshes) => {
    const client = new QueryClient()
    const keys = [
      ['workflows', 'map', 'p1'], ['workflows', 'list', 'p1', { archived: false }],
      ['workflows', 'versions', 'plan1'], ['workflows', 'plan', 'w1'], ['workflows', 'plan', 'other'],
    ['projects', 'p1', 'design', 'vision'], ['projects', 'p1', 'agreement', 'a1', 1],
    ]
    function Watcher() { useConversation('t1', undefined, 'p1'); return null }
    root = createRoot(document.createElement('div'))
    act(() => root!.render(<QueryClientProvider client={client}><Watcher /></QueryClientProvider>))
    act(() => sources[0].caughtUp(0))
    for (const queryKey of keys) await client.fetchQuery({ queryKey, staleTime: Infinity, queryFn: async () => ({ project_id: 'p1', plan_id: 'plan1' }) })
    act(() => sources[0].durable(1, kind, null, { plan_id: 'plan1', workflow_id: 'w1' }))
    expect(keys.map(key => client.getQueryState(key)?.isInvalidated)).toEqual(keys.map(() => refreshes))
    client.clear()
  })

  // A long reply must not trigger nested renders per delta and exceed React's update depth.
  it('streams a long reply without exceeding the update depth', async () => {
    const client = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity } } })
    const empty: History = { items: [], hasOlder: false, hasNewer: false, rangeEnd: null, knownHead: null, through: null,
      headReadStartedAt: 0, completedReadGeneration: 0, syncError: null, revision: 0 }
    client.setQueryData(historyKey('t1'), empty)
    client.setQueryData(threadOperationsKey('t1'), [
      { id: 'op1', status_kind: 'Running', cancel_requested_at: null, seq: 1 },
    ])
    root = createRoot(document.createElement('div'))
    const target = root
    act(() =>
      target.render(
        <StrictMode>
          <QueryClientProvider client={client}>
            <Probe />
          </QueryClientProvider>
        </StrictMode>,
      ),
    )
    const source = sources.find((s) => !s.closed)
    if (source === undefined) throw new Error('no open stream')
    act(() => source.caughtUp(0))
    // Frames as the browser delivers them: outside `act`, each a task of its own.
    Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: false })
    const errors: unknown[] = []
    const onError = (event: ErrorEvent) => errors.push(event.error)
    window.addEventListener('error', onError)
    vi.spyOn(console, 'error').mockImplementation((...args) => errors.push(String(args[0])))
    for (let i = 0; i < 120; i += 1) {
      source.emit('delta', JSON.stringify({ op: 'op1', text: 'x' }))
      await new Promise((resolve) => setTimeout(resolve, 0))
    }
    // The last words are drawn a moment after they arrive.
    await new Promise((resolve) => setTimeout(resolve, 60))
    window.removeEventListener('error', onError)
    Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })
    expect(errors).toEqual([])
    expect(shown).toBe('x'.repeat(120))
  })
})

describe('useActivityVisual', () => {
  const op = (status: string) => ({ id: 'op1', status_kind: status, cancel_requested_at: null, seq: 1 })
  const request = { request_id: 'r1', thread_id: 't1', agent: 'work', title: 'Run it', options: [], asked_at: '2026-11-01T12:00:00Z' }
  const asked = { ...entryOfKind('p1', 'PermissionAsked', 'Run it'), card: { request_id: 'r1' } }
  let visual: ActivityVisual | undefined
  function Activity() {
    const c = useConversation('t1')
    const value = useActivityVisual('t1', c)
    useEffect(() => { visual = value })
    return null
  }
  let waitingNow: (typeof request)[] = []
  function start(operations: unknown[], entries: unknown[] = [], waiting: (typeof request)[] = []) {
    waitingNow = waiting
    const answers: Record<string, () => unknown> = {
      '/api/threads/t1/entries': () => entries,
      '/api/threads/t1/operations': () => operations,
      '/api/aylul/permissions': () => waitingNow,
    }
    vi.stubGlobal('fetch', async (input: Request | string) => {
      const url = new URL(input instanceof Request ? input.url : String(input), 'http://localhost')
      const path = url.pathname
      if (path === '/api/threads/t1/entries/page') return Response.json(entryPageOf(entries as ThreadEntry[], url.searchParams))
      const answer = answers[path]
      return answer === undefined ? new Promise<Response>(() => {}) : Response.json(answer())
    })
    const client = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity } } })
    root = createRoot(document.createElement('div'))
    const target = root
    act(() => target.render(<QueryClientProvider client={client}><Activity /></QueryClientProvider>))
    const source = sources.find((s) => !s.closed)!
    return { client, source }
  }
  const settle = async () => { for (let i = 0; i < 4; i += 1) await act(async () => { await new Promise((resolve) => setTimeout(resolve, 20)) }) }
  const operationEvent = (source: FakeSource, seq: number, status: string) =>
    act(() => source.durable(seq, 'OperationStatusChanged', 'op1', { status_kind: status, cancel_requested: false }))
  const toolFrame = (status: string) => JSON.stringify({ op: 'op1', id: 'c1', kind: 'execute', title: 'Run', status, started_at: '2026-11-01T12:00:00Z' })

  afterEach(() => { vi.useRealTimers(); visual = undefined })

  it('follows approval, tool and writing from the running turn only', async () => {
    const { client, source } = start([op('Running')], [asked], [request])
    act(() => source.caughtUp(1))
    await settle()
    expect(visual?.state).toBe('waiting')
    waitingNow = []
    await act(async () => { await client.invalidateQueries({ queryKey: waitingPermissionsQuery.queryKey }) })
    await settle()
    expect(visual?.state).toBe('thinking')
    const draws = () => act(async () => { await new Promise((resolve) => setTimeout(resolve, 60)) })
    act(() => source.emit('tool', toolFrame('in_progress')))
    await draws()
    expect(visual?.state).toBe('tool')
    act(() => source.emit('tool', toolFrame('completed')))
    await draws()
    await act(async () => { source.emit('delta', JSON.stringify({ op: 'op1', text: 'hello' })); await new Promise((resolve) => setTimeout(resolve, 60)) })
    expect(visual?.state).toBe('writing')
    await act(async () => { source.emit('delta', JSON.stringify({ op: 'other', text: 'x' })); await new Promise((resolve) => setTimeout(resolve, 60)) })
    expect(visual?.state).toBe('writing')
  })

  it('ignores a stale tool frame of an earlier operation and a request of another turn', async () => {
    const old = { ...asked, operation_id: 'old' }
    const { source } = start([op('Running')], [old], [request])
    act(() => source.caughtUp(1))
    await settle()
    act(() => source.emit('tool', JSON.stringify({ op: 'old', id: 'c0', kind: 'execute', title: 'Run', status: 'in_progress', started_at: '2026-11-01T12:00:00Z' })))
    expect(visual?.state).toBe('thinking')
  })

  it('waits for a request of this thread whose card no loaded entry holds, and not for another thread', async () => {
    const other = start([op('Running')], [], [{ ...request, thread_id: 't2' }])
    act(() => other.source.caughtUp(1))
    await settle()
    expect(visual?.state).toBe('thinking')
    act(() => root?.unmount())
    sources = []
    const mine = start([op('Running')], [], [request])
    act(() => mine.source.caughtUp(1))
    await settle()
    expect(visual?.state).toBe('waiting')
  })

  it('celebrates a result seen live once, and never an initial terminal snapshot', async () => {
    const first = start([op('Completed')])
    act(() => first.source.caughtUp(1))
    await settle()
    expect(visual).toMatchObject({ state: 'completed', showTail: false })
    act(() => root?.unmount())
    sources = []
    const live = start([op('Running')])
    act(() => live.source.caughtUp(1))
    await settle()
    vi.useFakeTimers()
    expect(visual?.showTail).toBe(true)
    operationEvent(live.source, 2, 'Completed')
    expect(visual).toMatchObject({ state: 'completed', showTail: true })
    operationEvent(live.source, 2, 'Completed')
    act(() => { vi.advanceTimersByTime(4399) })
    expect(visual?.showTail).toBe(true)
    act(() => { vi.advanceTimersByTime(1) })
    expect(visual).toMatchObject({ state: 'completed', showTail: false })
  })

  it('shows a failure for its own interval', async () => {
    const { source } = start([op('Running')])
    act(() => source.caughtUp(1))
    await settle()
    vi.useFakeTimers()
    operationEvent(source, 2, 'Failed')
    expect(visual).toMatchObject({ state: 'error', showTail: true })
    act(() => { vi.advanceTimersByTime(4000) })
    expect(visual?.showTail).toBe(false)
  })
})
