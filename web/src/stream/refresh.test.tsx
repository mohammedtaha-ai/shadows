// @vitest-environment happy-dom
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { classifyRefresh, dispatchRefresh } from './refresh'
import { groupKeys } from '@/api/groups'
import { FakeSource } from '@/test/fake-event-source'
import { usePlanEvents } from './use-plan-events'
import { useProjectEvents } from './use-project-events'
import { useThreadStream } from './use-thread-stream'
import { waitingPermissionsQuery } from '@/api/permissions'
import * as standing from '@/api/standing'
import { workModesQuery } from '@/api/work-modes'
import { workChangesQuery, workQuery, worksQuery } from '@/api/works'
import { historyKey, historyQuery, loadWindow, threadKeys, type History, type ThreadEntry } from '@/api/threads'
import { entryPageOf } from '@/test/fake-daemon'
import { agentEntry, userEntry } from '@/test/contract-fixtures'
import { designKeys } from '@/api/design'
import { attemptChecksQuery, attemptConflictQuery, attemptsQuery, lastRecheckQuery, planUsageQuery, recheckRowsQuery, taskRunQuery } from '@/api/runs'
import { planProgressQuery, workflowKeys } from '@/api/workflows'
import { elementRevisionsQuery, elementsQuery, projectStateQuery } from '@/api/project-state'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

it.each([
  'VisionProposalDeclined', 'MapProposalDeclined', 'RoadmapProposalDeclined', 'DecisionDeclined',
  'ProposalWithdrawn',
])('a_declined_or_withdrawn_proposal_refreshes_design: %s', kind => {
  expect(classifyRefresh({
    kind, seq: 1, threadId: null, operationId: null, projectId: 'p1', payload: {},
  })).toContainEqual({ kind: 'design', projectId: 'p1' })
})

it('refreshes task choices on TaskExecutorChosen without reading attempt history again', () => {
  const client = new QueryClient()
  const taskKey = taskRunQuery('w1', 1, 1).queryKey
  const attemptsKey = attemptsQuery('w1', 1, 1).queryKey
  for (const key of [taskKey, attemptsKey]) client.getQueryCache().build(client, { queryKey: key })
  dispatchRefresh(client, classifyRefresh({
    kind: 'TaskExecutorChosen', seq: 1, threadId: null, operationId: null,
    payload: { project_id: 'p1', plan_id: 'p1', task: 1 },
  }))
  expect(client.getQueryState(taskKey)?.isInvalidated).toBe(true)
  expect(client.getQueryState(attemptsKey)?.isInvalidated).toBe(false)
  client.clear()
})

it.each(['AgentMessage', 'UserMessage', 'ToolCall'])('only assistant entries refresh conversation order: %s', kind => {
  const client = new QueryClient()
  const key = threadKeys.list('p1')
  client.getQueryCache().build(client, { queryKey: key })
  dispatchRefresh(client, classifyRefresh({
    kind: 'ThreadEntryAppended', seq: 1, threadId: 't1', operationId: null,
    payload: { ordinal: 1, kind },
  }))
  expect(client.getQueryState(key)?.isInvalidated).toBe(kind === 'AgentMessage')
  client.clear()
})

it('refreshes thread lists and the destination entries after a design handoff', () => {
  expect(classifyRefresh({
    kind: 'ThreadEntryAppended', seq: 1, threadId: 't1', operationId: null,
    payload: { ordinal: 1, kind: 'DesignHandoff' },
  })).toEqual([{ kind: 'entry-appended', threadId: 't1', ordinal: 1 }, { kind: 'thread-lists' }])
})

it.each(['DecisionProposed', 'DecisionAccepted'])('decision_events_refetch_the_decisions: %s', kind => {
  const client = new QueryClient()
  const key = designKeys.decisions('p1')
  client.getQueryCache().build(client, { queryKey: key })
  dispatchRefresh(client, classifyRefresh({
    kind, seq: 1, threadId: null, operationId: null, projectId: 'p1', payload: { project_id: 'p1' },
  }))
  expect(client.getQueryState(key)?.isInvalidated).toBe(true)
  client.clear()
})

it('a work that moved on reads itself, its files and its list again, and no other work', () => {
  const client = new QueryClient()
  const mine = [worksQuery('p1').queryKey, workQuery('k1').queryKey, workChangesQuery('k1', false).queryKey]
  const others = [worksQuery('p2').queryKey, workQuery('k2').queryKey, workModesQuery('p1').queryKey]
  for (const key of [...mine, ...others]) client.getQueryCache().build(client, { queryKey: key as readonly unknown[] })
  dispatchRefresh(client, classifyRefresh({
    kind: 'WorkspaceChanged', seq: 1, threadId: null, operationId: null, projectId: 'p1', payload: { workspace_id: 'k1', state: 'ready' },
  }))
  for (const key of mine) expect(client.getQueryState(key)?.isInvalidated).toBe(true)
  for (const key of others) expect(client.getQueryState(key)?.isInvalidated).toBe(false)
  dispatchRefresh(client, classifyRefresh({ kind: 'WorkSettingsChanged', seq: 2, threadId: null, operationId: null, projectId: 'p1', payload: null }))
  expect(client.getQueryState(workModesQuery('p1').queryKey)?.isInvalidated).toBe(true)
  client.clear()
})

it('a MessageAdded refreshes its group, its log and the list', async () => {
  const client = new QueryClient()
  const keys = [groupKeys.detail('g1'), groupKeys.messages('g1'), groupKeys.list, groupKeys.detail('other')]
  for (const key of keys) client.getQueryCache().build(client, { queryKey: key })
  dispatchRefresh(client, classifyRefresh({
    kind: 'MessageAdded', seq: 12, threadId: null, operationId: null,
    projectId: 'p1', payload: { group_id: 'g1', seq: 2 },
  }))
  expect(keys.map(key => client.getQueryState(key)?.isInvalidated)).toEqual([true, true, true, false])
  client.clear()
})

it('batches replayed group messages until the project is caught up', () => {
  const client = new QueryClient()
  const sources: FakeSource[] = []
  const root = createRoot(document.createElement('div'))
  vi.stubGlobal('EventSource', class extends FakeSource { constructor(url: string) { super(url); sources.push(this) } })
  const keys = [groupKeys.detail('g1'), groupKeys.messages('g1'), groupKeys.list]
  const invalidated = () => keys.map(key => client.getQueryState(key)?.isInvalidated)
  function View() { useProjectEvents('p1'); return null }
  try {
    for (const key of keys) client.getQueryCache().build(client, { queryKey: key })
    act(() => root.render(<QueryClientProvider client={client}><View /></QueryClientProvider>))
    act(() => {
      sources[0].durable(1, 'MessageAdded', null, { group_id: 'g1', seq: 1 })
      sources[0].durable(2, 'MessageAdded', null, { group_id: 'g1', seq: 2 })
    })
    expect(invalidated()).toEqual([false, false, false])
    act(() => sources[0].caughtUp(2))
    expect(invalidated()).toEqual([true, true, true])
  } finally { act(() => root.unmount()); client.clear(); vi.unstubAllGlobals() }
})

it('PermissionsChanged on the project stream refetches the waiting list and reconnect reconciles it', async () => {
  const client = new QueryClient()
  const sources: FakeSource[] = []
  vi.stubGlobal('EventSource', class extends FakeSource { constructor(url: string) { super(url); sources.push(this) } })
  let reads = 0
  const options = { ...waitingPermissionsQuery, queryFn: async () => { reads++; return [] } }
  const root = createRoot(document.createElement('div'))
  function View() { useProjectEvents('p1'); return null }
  const observer = client.getQueryCache()
  try {
    await client.fetchQuery(options)
    const { QueryObserver } = await import('@tanstack/react-query')
    const watch = new QueryObserver(client, options)
    const release = watch.subscribe(() => {})
    act(() => root.render(<QueryClientProvider client={client}><View /></QueryClientProvider>))
    const project = sources[0]
    act(() => project.caughtUp(0)); await new Promise(resolve => setTimeout(resolve, 0))
    const before = reads
    act(() => project.durable(1, 'PermissionsChanged', null, { request_id: 'r1', state: 'asked' }))
    await new Promise(resolve => setTimeout(resolve, 0))
    expect(reads).toBeGreaterThan(before)
    const afterEvent = reads
    act(() => project.caughtUp(1)); await new Promise(resolve => setTimeout(resolve, 0))
    expect(reads).toBeGreaterThan(afterEvent)
    release()
  } finally { act(() => root.unmount()); observer.clear(); client.clear(); vi.unstubAllGlobals() }
})

it('does not read a work again for each of ten projects that catch up together', async () => {
  const client = new QueryClient()
  let [begun, end] = [0, () => {}]
  const { QueryObserver } = await import('@tanstack/react-query')
  const release = new QueryObserver(client, {
    ...workQuery('k1'), queryFn: () => new Promise<never>(resolve => { begun++; end = () => (resolve as (value: unknown) => void)({}) }),
  }).subscribe(() => {})
  const answer = async () => { end(); await new Promise(resolve => setTimeout(resolve, 0)) }
  await answer()
  for (let project = 0; project < 10; project++) dispatchRefresh(client, [{ kind: 'works' }])
  await new Promise(resolve => setTimeout(resolve, 0))
  expect(begun).toBe(2)
  // One more after it, for what the other nine announced while it ran.
  await answer()
  expect(begun).toBe(3)
  await answer()
  expect(begun).toBe(3)
  release(); client.clear()
})

it.each(['WorkflowDraftStarted', 'WorkflowEdited', 'WorkflowFrozen', 'PlanArchived', 'PlanUnarchived'])('classifies the full plan refresh union for %s', kind => {
  expect(classifyRefresh({ kind, seq: 1, threadId: 't1', operationId: null, payload: {}, projectId: 'p1' })).toEqual([
    { kind: 'workflows' }, { kind: 'design', projectId: 'p1' }, { kind: 'agreement-versions', projectId: 'p1' },
    { kind: 'project-state', projectId: 'p1' },
  ])
})

it('ignores unknown kinds and reads a supplied project identifier without cache access', () => {
  expect(classifyRefresh({ kind: 'unknown', seq: 1, threadId: null, operationId: null, payload: null })).toEqual([])
  expect(classifyRefresh({ kind: 'PlanArchived', seq: 1, threadId: 't1', operationId: null, payload: { project_id: 'p2' } })).toEqual([
    { kind: 'workflows' }, { kind: 'design', projectId: 'p2' }, { kind: 'agreement-versions', projectId: 'p2' },
    { kind: 'project-state', projectId: 'p2' },
  ])
})

it('preserves project and writer delivery with overlapping sequences, batching replayed archive and unarchive', async () => {
  const client = new QueryClient()
  const sources: FakeSource[] = []
  vi.stubGlobal('EventSource', class extends FakeSource {
    constructor(url: string) { super(url); sources.push(this) }
  })
  const root = createRoot(document.createElement('div'))
  const seen: number[] = []
  const keys = [
    ['workflows', 'plan', 'w1'], ['workflows', 'map', 'other'],
    ['projects', 'p1', 'design', 'vision'], ['projects', 'p1', 'agreement', 'a1', 1],
  ]
  const seed = async () => {
    for (const queryKey of keys) await client.fetchQuery({ queryKey, queryFn: async () => ({}), staleTime: Infinity })
  }
  const invalidated = () => keys.map(key => client.getQueryState(key)?.isInvalidated)
  function Watchers() {
    useProjectEvents('p1')
    usePlanEvents('t1', 'p1')
    useThreadStream('t1', event => seen.push(event.seq), undefined, 'p1')
    return null
  }
  try {
    act(() => root.render(<QueryClientProvider client={client}><Watchers /></QueryClientProvider>))
    expect(sources).toHaveLength(2)
    const project = sources.find(s => s.url.includes('/projects/'))!
    const thread = sources.find(s => s.param('thread_id') === 't1')!
    await seed()
    act(() => {
      thread.durable(7, 'PlanArchived', null, {})
      thread.durable(8, 'PlanUnarchived', null, {})
      project.durable(7, 'PlanArchived', null, { plan_id: 'plan1', workflow_id: 'w1' })
    })
    expect(invalidated()).toEqual([false, false, false, false])
    act(() => thread.caughtUp(8))
    expect(invalidated()).toEqual([true, true, true, true])
    expect(seen).toEqual([7, 8])
    await seed()
    act(() => project.caughtUp(7))
    expect(invalidated()).toEqual([true, true, true, true])
    await seed()
    act(() => project.durable(9, 'PlanUnarchived', null, { plan_id: 'plan1', workflow_id: 'w1' }))
    expect(invalidated()).toEqual([true, true, true, true])
    await seed()
    act(() => thread.durable(9, 'WorkflowFrozen', null, {}))
    expect(invalidated()).toEqual([true, true, true, true])
    expect(seen).toEqual([7, 8, 9])
  } finally { act(() => root.unmount()); client.clear(); vi.unstubAllGlobals() }
})

it('refreshes once per event however many views share a stream, and a late view on a live stream refetches nothing it already watches', async () => {
  const client = new QueryClient()
  const sources: FakeSource[] = []
  vi.stubGlobal('EventSource', class extends FakeSource {
    constructor(url: string) { super(url); sources.push(this) }
  })
  const invalidate = vi.spyOn(client, 'invalidateQueries')
  const calls = (head: string) => invalidate.mock.calls.filter(([filters]) => filters?.queryKey?.[0] === head).length
  const root = createRoot(document.createElement('div'))
  function Card() { usePlanEvents('t1', 'p1'); return null }
  function View() { useProjectEvents('p1'); return null }
  const render = (cards: number) => root.render(<QueryClientProvider client={client}>
    {Array.from({ length: cards }, (_, i) => <Card key={i} />)}<View /><View />
  </QueryClientProvider>)
  try {
    act(() => render(3))
    const project = sources.find(s => s.url.includes('/projects/'))!
    const thread = sources.find(s => s.param('thread_id') === 't1')!
    act(() => { thread.caughtUp(0); project.caughtUp(0) })
    invalidate.mockClear()
    act(() => thread.durable(1, 'WorkflowEdited'))
    expect(calls('workflows')).toBe(1)
    invalidate.mockClear()
    act(() => project.durable(1, 'ProjectDesignChanged'))
    expect(invalidate.mock.calls.filter(([filters]) => filters?.queryKey?.[2] === 'design').length).toBe(1)
    invalidate.mockClear()
    act(() => render(6))
    expect(invalidate).not.toHaveBeenCalled()
  } finally { act(() => root.unmount()); client.clear(); vi.unstubAllGlobals() }
})

it('reads the standing again at any event of a project’s stream, once for a whole replay', () => {
  const client = new QueryClient()
  const sources: FakeSource[] = []
  vi.stubGlobal('EventSource', class extends FakeSource {
    constructor(url: string) { super(url); sources.push(this) }
  })
  const read = vi.spyOn(standing, 'invalidateStanding').mockResolvedValue(undefined)
  const root = createRoot(document.createElement('div'))
  function View() { useProjectEvents('p1'); return null }
  try {
    act(() => root.render(<QueryClientProvider client={client}><View /></QueryClientProvider>))
    act(() => { sources[0].durable(1, 'PersonQuestionChanged'); sources[0].durable(2, 'OperationCompleted') })
    expect(read).not.toHaveBeenCalled()
    act(() => sources[0].caughtUp(2))
    expect(read).toHaveBeenCalledTimes(1)
    // A kind this page has never heard of may still move what waits.
    act(() => sources[0].durable(3, 'SomethingNew'))
    expect(read).toHaveBeenCalledTimes(2)
  } finally { act(() => root.unmount()); client.clear(); read.mockRestore(); vi.unstubAllGlobals() }
})

it('a conversation joining a live writer stream reads its entries and operations once', () => {
  const client = new QueryClient()
  const sources: FakeSource[] = []
  vi.stubGlobal('EventSource', class extends FakeSource {
    constructor(url: string) { super(url); sources.push(this) }
  })
  const invalidate = vi.spyOn(client, 'invalidateQueries')
  const heads = () => invalidate.mock.calls.map(([filters]) => (filters?.queryKey ?? []).join('/'))
  const root = createRoot(document.createElement('div'))
  function Card() { usePlanEvents('t1', 'p1'); return null }
  function Conversation() { useThreadStream('t1', undefined, undefined, 'p1'); return null }
  const render = (conversation: boolean) => root.render(<QueryClientProvider client={client}>
    <Card />{conversation && <Conversation />}
  </QueryClientProvider>)
  try {
    act(() => render(false))
    act(() => sources[0].caughtUp(0))
    invalidate.mockClear()
    act(() => render(true))
    expect(sources).toHaveLength(1)
    expect(heads()).toEqual(['threads/t1/entries', 'threads/t1/operations'])
  } finally { act(() => root.unmount()); client.clear(); vi.unstubAllGlobals() }
})

const STATE_KINDS = [
  'WorkflowDraftStarted', 'WorkflowEdited', 'WorkflowFrozen', 'PlanArchived', 'PlanUnarchived',
  'DesignElementChanged', 'CodeRecordChanged', 'TaskProgressChanged', 'ProjectDesignChanged',
  'MapProposed', 'RoadmapProposed', 'RoadmapApproved',
]

it.each(STATE_KINDS)('project_state_events_refetch_the_state_and_the_elements: %s', kind => {
  const client = new QueryClient()
  const keys = [projectStateQuery('p1').queryKey, projectStateQuery('p1', 'web').queryKey, elementsQuery('p1').queryKey]
  for (const queryKey of keys) client.getQueryCache().build(client, { queryKey })
  dispatchRefresh(client, classifyRefresh({
    kind, seq: 1, threadId: null, operationId: null, projectId: 'p1', payload: { project_id: 'p1' },
  }))
  expect(keys.map(key => client.getQueryState(key)?.isInvalidated)).toEqual([true, true, true])
  client.clear()
})

it('a_design_element_change_refetches_only_that_elements_revisions', () => {
  const client = new QueryClient()
  const keys = [elementRevisionsQuery('p1', 'E3').queryKey, elementRevisionsQuery('p1', 'E4').queryKey]
  for (const queryKey of keys) client.getQueryCache().build(client, { queryKey })
  dispatchRefresh(client, classifyRefresh({
    kind: 'DesignElementChanged', seq: 1, threadId: null, operationId: null,
    payload: { project_id: 'p1', element_id: 'E3', revision: 2 },
  }))
  expect(keys.map(key => client.getQueryState(key)?.isInvalidated)).toEqual([true, false])
  client.clear()
})

it('task_progress_and_record_changes_name_the_project_state_and_the_task', () => {
  const only = [{ kind: 'project-state', projectId: 'p1' }]
  expect(classifyRefresh({
    kind: 'TaskProgressChanged', seq: 1, threadId: null, operationId: null,
    payload: { project_id: 'p1', workflow_id: 'w1', version: 1, task: 1, attempt_id: null },
  })).toEqual([...only, { kind: 'project-executions', projectId: 'p1' }, { kind: 'waiting-checks', projectId: 'p1' }, { kind: 'task-progress', workflowId: 'w1', version: 1, task: 1 }])
  expect(classifyRefresh({
    kind: 'CodeRecordChanged', seq: 2, threadId: null, operationId: null, payload: { project_id: 'p1' },
  })).toEqual(only)
})

it('task_progress_refreshes_that_tasks_run_attempts_and_plan_progress_and_no_other', () => {
  const client = new QueryClient()
  const mine = [taskRunQuery('w1', 1, 2).queryKey, attemptsQuery('w1', 1, 2).queryKey, planProgressQuery('w1', 1).queryKey,
    planUsageQuery('w1', 1).queryKey, ['runs', 'project-executions', 'p1']]
  const others = [taskRunQuery('w1', 1, 3).queryKey, attemptsQuery('w1', 1, 3).queryKey, planProgressQuery('w1', 2).queryKey, planProgressQuery('w2', 1).queryKey,
    ['runs', 'project-executions', 'p2']]
  for (const queryKey of [...mine, ...others]) client.getQueryCache().build(client, { queryKey })
  dispatchRefresh(client, classifyRefresh({
    kind: 'TaskProgressChanged', seq: 1, threadId: null, operationId: null, projectId: 'p1',
    payload: { project_id: 'p1', workflow_id: 'w1', version: 1, task: 2, attempt_id: 'a1' },
  }))
  expect(mine.map(key => client.getQueryState(key)?.isInvalidated)).toEqual([true, true, true, true, true])
  expect(others.map(key => client.getQueryState(key)?.isInvalidated)).toEqual([false, false, false, false, false])
  client.clear()
})

it('task_progress_refreshes_the_checks_and_conflict_of_its_attempt_and_no_other', () => {
  const client = new QueryClient()
  const mine = [attemptChecksQuery('a1', 'p1').queryKey, attemptConflictQuery('a1').queryKey]
  const others = [attemptChecksQuery('a2', 'p1').queryKey, attemptConflictQuery('a2').queryKey]
  for (const queryKey of [...mine, ...others]) client.getQueryCache().build(client, { queryKey })
  dispatchRefresh(client, classifyRefresh({
    kind: 'TaskProgressChanged', seq: 1, threadId: null, operationId: null, projectId: 'p1',
    payload: { project_id: 'p1', workflow_id: 'w1', version: 1, task: 2, attempt_id: 'a1' },
  }))
  expect(mine.map(key => client.getQueryState(key)?.isInvalidated)).toEqual([true, true])
  expect(others.map(key => client.getQueryState(key)?.isInvalidated)).toEqual([false, false])
  client.clear()
})

it.each(['TaskProgressChanged', 'RecheckStarted', 'RecheckFinished'])('%s refreshes only the project’s other waiting checks', kind => {
  const client = new QueryClient()
  const keys = [attemptChecksQuery('a1', 'p1').queryKey, attemptChecksQuery('a2', 'p1').queryKey,
    attemptChecksQuery('a3', 'p2').queryKey]
  keys.forEach((queryKey, index) => client.getQueryCache().build(client, {
    queryKey,
    initialData: { confirmation: { state: index === 1 ? 'passed' : 'waiting', head: null, waiting_for: null }, checks: [] },
  }))
  dispatchRefresh(client, classifyRefresh({ kind, seq: 1, threadId: null, operationId: null, payload: { project_id: 'p1' } }))
  expect(keys.map(key => client.getQueryState(key)?.isInvalidated)).toEqual([true, false, false])
  client.clear()
})

it.each(['RecheckStarted', 'RecheckFinished'])('%s_refreshes_that_workflows_recheck_and_that_batchs_rows_and_no_other', kind => {
  const client = new QueryClient()
  const mine = [lastRecheckQuery('w1').queryKey, recheckRowsQuery('r1').queryKey]
  const others = [lastRecheckQuery('w2').queryKey, recheckRowsQuery('r2').queryKey]
  for (const queryKey of [...mine, ...others]) client.getQueryCache().build(client, { queryKey })
  dispatchRefresh(client, classifyRefresh({
    kind, seq: 1, threadId: null, operationId: null, projectId: 'p1',
    payload: { project_id: 'p1', workflow_id: 'w1', recheck_id: 'r1' },
  }))
  expect(mine.map(key => client.getQueryState(key)?.isInvalidated)).toEqual([true, true])
  expect(others.map(key => client.getQueryState(key)?.isInvalidated)).toEqual([false, false])
  client.clear()
})

it('the_task_queries_have_no_interval', () => {
  for (const options of [taskRunQuery('w1', 1, 1), attemptsQuery('w1', 1, 1), planProgressQuery('w1', 1)]) {
    expect('refetchInterval' in options).toBe(false)
  }
})

it('replayed_state_events_reconcile_the_state_once_at_caught_up', () => {
  const client = new QueryClient()
  const sources: FakeSource[] = []
  vi.stubGlobal('EventSource', class extends FakeSource { constructor(url: string) { super(url); sources.push(this) } })
  const root = createRoot(document.createElement('div'))
  const invalidate = vi.spyOn(client, 'invalidateQueries')
  const reads = () => invalidate.mock.calls.filter(([filters]) => filters?.queryKey?.[3] === 'reads').length
  function View() { useProjectEvents('p1'); return null }
  try {
    client.getQueryCache().build(client, { queryKey: projectStateQuery('p1').queryKey })
    act(() => root.render(<QueryClientProvider client={client}><View /></QueryClientProvider>))
    const project = sources.find(s => s.url.includes('/projects/'))!
    act(() => {
      project.durable(1, 'TaskProgressChanged', null, { project_id: 'p1', workflow_id: 'w1', version: 1, task: 1, attempt_id: null })
      project.durable(2, 'CodeRecordChanged', null, { project_id: 'p1' })
      project.durable(3, 'DesignElementChanged', null, { project_id: 'p1', element_id: 'E1', revision: 1 })
    })
    expect(reads()).toBe(0)
    act(() => project.caughtUp(3))
    expect(reads()).toBe(1)
    act(() => project.durable(4, 'TaskProgressChanged', null, { project_id: 'p1', workflow_id: 'w1', version: 1, task: 1, attempt_id: 'a1' }))
    expect(reads()).toBe(2)
  } finally { act(() => root.unmount()); client.clear(); vi.unstubAllGlobals() }
})

it.each(['ThreadRetitled', 'ThreadRemoved', 'OperationCompleted'])('a project stream refreshes the thread lists on %s', kind => {
  const targets = classifyRefresh({ kind, seq: 1, threadId: null, operationId: null, payload: {}, projectId: 'p1' })
  expect(targets).toContainEqual({ kind: 'thread-lists' })
})

it('a_design_change_refetches_the_plan_reads_that_name_its_links', () => {
  const client = new QueryClient()
  const key = workflowKeys.plan('w1')
  client.getQueryCache().build(client, { queryKey: key })
  dispatchRefresh(client, classifyRefresh({
    kind: 'ProjectDesignChanged', seq: 1, threadId: null, operationId: null, projectId: 'p1', payload: { project_id: 'p1' },
  }))
  expect(client.getQueryState(key)?.isInvalidated).toBe(true)
  client.clear()
})

describe('the transcript follows the stream', () => {
  const row = (ordinal: number, extra: Partial<ThreadEntry> = {}): ThreadEntry =>
    ({ ...(ordinal % 2 ? userEntry : agentEntry)(`e${ordinal}`, `b${ordinal}`), ordinal, ...extra })
  let rows: ThreadEntry[]
  let urls: string[]
  const sources: FakeSource[] = []
  beforeEach(() => {
    rows = Array.from({ length: 300 }, (_, index) => row(index + 1))
    urls = []
    sources.length = 0
    vi.stubGlobal('EventSource', class extends FakeSource { constructor(url: string) { super(url); sources.push(this) } })
    vi.stubGlobal('fetch', async (request: Request) => {
      const url = new URL(request.url)
      urls.push(url.pathname.replace('/api/threads/t1/', '') + url.search)
      const single = /\/entries\/([^/]+)$/.exec(url.pathname)
      if (single && single[1] !== 'page') return Response.json(rows.find(entry => entry.id === single[1]))
      return Response.json(entryPageOf(rows, url.searchParams))
    })
  })
  afterEach(() => vi.unstubAllGlobals())
  const pause = (ms = 90) => act(async () => { await new Promise(resolve => setTimeout(resolve, ms)) })

  it('reconciles once on caught-up, however many appends were replayed', async () => {
    const client = new QueryClient()
    await client.fetchQuery(historyQuery('t1'))
    urls.length = 0
    const root = createRoot(document.createElement('div'))
    function View() { useThreadStream('t1', undefined, undefined, 'p1'); return null }
    try {
      act(() => root.render(<QueryClientProvider client={client}><View /></QueryClientProvider>))
      const thread = sources.find(source => source.param('thread_id') === 't1')!
      for (let ordinal = 301; ordinal <= 305; ordinal++) rows.push(row(ordinal))
      act(() => { for (let seq = 1; seq <= 5; seq++) thread.durable(seq, 'ThreadEntryAppended', null, { ordinal: 300 + seq, kind: 'UserMessage' }) })
      await pause()
      expect(urls.filter(url => url.startsWith('entries/page'))).toEqual([])
      act(() => thread.caughtUp(5))
      await pause()
      expect(urls.filter(url => url.startsWith('entries/page'))).toEqual(['entries/page?limit=200&after=300'])
      expect(client.getQueryData<History>(historyKey('t1'))?.rangeEnd).toBe(305)
    } finally { act(() => root.unmount()); client.clear() }
  })

  it('a live burst of appends is one read, and an unrelated project event reads nothing', async () => {
    const client = new QueryClient()
    await client.fetchQuery(historyQuery('t1'))
    urls.length = 0
    const root = createRoot(document.createElement('div'))
    function View() { useThreadStream('t1', undefined, undefined, 'p1'); useProjectEvents('p1'); return null }
    try {
      act(() => root.render(<QueryClientProvider client={client}><View /></QueryClientProvider>))
      const thread = sources.find(source => source.param('thread_id') === 't1')!
      const project = sources.find(source => source.url.includes('/projects/'))!
      act(() => { thread.caughtUp(0); project.caughtUp(0) })
      await pause()
      urls.length = 0
      act(() => project.durable(1, 'ProjectDesignChanged', null, { project_id: 'p1' }))
      await pause()
      expect(urls.filter(url => url.startsWith('entries'))).toEqual([])
      for (let ordinal = 301; ordinal <= 310; ordinal++) rows.push(row(ordinal))
      act(() => { for (let ordinal = 301; ordinal <= 310; ordinal++) thread.durable(ordinal, 'ThreadEntryAppended', null, { ordinal, kind: 'UserMessage' }) })
      await pause()
      expect(urls.filter(url => url.startsWith('entries'))).toEqual(['entries/page?limit=200&after=300'])
    } finally { act(() => root.unmount()); client.clear() }
  })

  it('resolves a suggestion outside the head by its id and leaves the rest', async () => {
    const client = new QueryClient()
    rows[4] = row(5, { id: 'sugg', kind: 'DesignTargetSuggestion', card: { status: 'pending' } })
    await client.fetchQuery(historyQuery('t1'))
    await loadWindow(client, 't1', { around: 5 })
    expect(client.getQueryData<History>(historyKey('t1'))?.items.find(entry => entry.id === 'sugg')?.card?.status).toBe('pending')
    rows[4] = row(5, { id: 'sugg', kind: 'DesignTargetSuggestion', card: { status: 'confirmed' } })
    urls.length = 0
    dispatchRefresh(client, classifyRefresh({
      kind: 'DesignTargetSuggestionResolved', seq: 1, threadId: 't1', operationId: null, projectId: 'p1',
      payload: { thread_id: 't1', project_id: 'p1', entry_id: 'sugg', status: 'confirmed' },
    }))
    await pause()
    expect(urls.filter(url => url.startsWith('entries'))).toEqual(['entries/sugg'])
    expect(client.getQueryData<History>(historyKey('t1'))?.items.find(entry => entry.id === 'sugg')?.card?.status).toBe('confirmed')
    // Without a named entry, only the loaded cards still pending are read again.
    urls.length = 0
    dispatchRefresh(client, classifyRefresh({
      kind: 'DesignTargetsChanged', seq: 2, threadId: 't1', operationId: null, projectId: 'p1', payload: { project_id: 'p1', thread_id: 't1' },
    }))
    await pause()
    expect(urls.filter(url => url.startsWith('entries'))).toEqual([])
    client.clear()
  })
})
