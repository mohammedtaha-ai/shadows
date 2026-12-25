// @vitest-environment happy-dom
//
// The conversation screen over a faked daemon: opened (as after a reload) while
// a turn is running, it shows Running and a Stop that reaches the daemon, and
// the turn's durable ending returns it to Send.

import { act } from 'react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { ThreadEntry } from '@/api/threads'
import { agentEntry, entryOfKind, runningOperation, threadFixture, toolCardEntry, toolCardFixture, userEntry } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, until } from '@/test/test-app'

const operation = (status_kind: string) => ({
  id: 'op1',
  kind: 'PlannerTurn',
  status_kind,
  seq: 4,
  thread_id: 't1',
  runtime_instance_id: 'r',
  created_at: '2026-09-23T00:00:00Z',
  invocation: null,
})

const DAEMON = {
  'GET /api/projects': [
    { id: 'p1', slug: 'demo', name: 'Demo', directory: 'C:\\work\\demo', created_at: 'x' },
  ],
  'GET /api/projects/p1/threads': [
    { id: 't1', project_id: 'p1', title: 'Conversation 1', status: 'Open', created_at: 'x' },
  ],
  'GET /api/threads/t1/entries': [
    {
      id: 'e1',
      thread_id: 't1',
      ordinal: 1,
      kind: 'UserMessage',
      author: { kind: 'User', id: 'local' },
      body: 'Plan the thing',
      refs: [],
      attachments: [],
      created_at: 'x',
    },
  ],
  'GET /api/threads/t1/operations': [operation('Running')],
  'POST /api/operations/op1/stop': operation('Running'),
}

let app: TestApp | null = null
it('retry reads failed entries once without reopening the session',async()=>{
  let reads=0
  app=await startApp('/projects/p1/threads/t1',{...answers(),
    'GET /api/threads/t1/entries':()=>++reads===1?Response.json({code:'REQUEST_TIMEOUT',message:'timeout'},{status:504}):Response.json(DAEMON['GET /api/threads/t1/entries'])})
  await until(()=>!!app?.button('Retry'))
  act(()=>app?.button('Retry')?.click())
  await until(()=>!!app?.text().includes('Plan the thing'))
  expect(reads).toBe(2)
  expect(app.calls.filter(c=>c==='POST /api/threads/t1/session')).toHaveLength(1)
})
afterEach(() => {
  app?.unmount()
  app = null
})

it('opens a conversation that could not be read once it is asked for again', async () => {
  let down = true
  const broken = () => Response.json({ error: { code: 'INTERNAL', message: 'broken' } }, { status: 500 })
  const table = { ...answers(), ...DAEMON }
  const a = app = await startApp('/projects/p1/threads/t1', {
    ...table,
    'GET /api/projects/p1/threads': () => down ? broken() : Response.json(DAEMON['GET /api/projects/p1/threads']),
    'GET /api/threads/t1': () => down ? broken() : Response.json(threadFixture),
  })
  const retry = () => [...a.container.querySelectorAll<HTMLButtonElement>('main button')].find(b => b.textContent === 'Retry')
  await until(() => retry() !== undefined)
  down = false
  act(() => retry()!.click())
  await until(() => a.text().includes('Plan the thing'))
})

it('shows a history skeleton until durable messages arrive and the stream catches up', async () => {
  let finish!: (response: Response) => void
  const pending = new Promise<Response>(resolve => { finish = resolve })
  const a = app = await startApp('/projects/p1/threads/t1', {
    ...answers(), 'GET /api/threads/t1/entries': () => pending,
  })
  const loading = () => a.container.querySelector('[role="status"][aria-label="Loading history"]')
  try {
    await until(() => loading() !== null)
    expect(loading()?.querySelector('[data-slot="skeleton"]')).not.toBeNull()
  } finally {
    await act(async () => { finish(Response.json([userEntry('saved', 'Saved conversation history')])) })
  }
  await until(() => a.text().includes('Saved conversation history'))
  await until(() => a.sources.some(source => source.param('thread_id') === 't1'))
  expect(loading()).not.toBeNull()
  await act(async () => a.sources.find(source => source.param('thread_id') === 't1')!.caughtUp(0))
  await until(() => loading() === null)
  expect(loading()).toBeNull()
})

it('shows the project stage in the conversation header', async () => {
  let stage = { stage: 'map', missing: ['database'] }
  const a = app = await startApp('/projects/p1/threads/t1', {
    ...answers(), 'GET /api/projects/p1/stage': () => Response.json(stage),
  })
  await until(() => a.button('Conversation details') !== undefined)
  await act(async () => a.button('Conversation details')?.click())
  const header = () => document.querySelector('[data-slot="popover-content"][aria-label="Conversation details"]')
  await until(() => header()?.textContent?.includes('Stage: map') === true)
  expect(header()?.textContent).toContain('missing database')
  stage = { stage: 'structure', missing: [] }
  const stream = a.sources.find(source => source.url.includes('/projects/p1/events'))!
  act(() => stream.durable(1, 'ProjectDesignChanged'))
  await until(() => header()?.textContent?.includes('Stage: structure') === true)
  expect(header()?.textContent).not.toContain('missing')
})

it('shows a deleted conversation read only', async () => {
  const table = answers({ entries: [userEntry('u1', 'A message kept in history')] })
  table['GET /api/projects/p1/threads'] = []
  table['GET /api/threads/t1'] = { ...threadFixture, removed_at: '2026-10-02T18:00:00Z' }
  const a = (app = await startApp('/projects/p1/threads/t1', table))
  await until(() => a.text().includes('This conversation was deleted. You can read it, but not write in it.'))
  await until(() => a.text().includes('A message kept in history'))
  expect(a.calls).toContain('GET /api/threads/t1')
  expect(a.calls).not.toContain('POST /api/threads/t1/session')
  expect(a.container.querySelector('textarea')).toBeNull()
  expect(a.button('Send')).toBeUndefined()
})

describe('the conversation, opened while a turn runs', () => {
  it('shows Running and a Stop that reaches the daemon, until the turn ends', async () => {
    const a = (app = await startApp('/projects/p1/threads/t1', DAEMON))
    await until(() => a.button('Stop') !== undefined)
    expect(a.container.textContent).toContain('Running')
    expect(a.container.textContent).toContain('Plan the thing')
    expect(a.container.textContent).toContain('Runs in C:\\work\\demo')
    expect(a.button('Send')).toBeUndefined()

    await act(async () => a.button('Stop')?.click())
    await until(() => a.calls.includes('POST /api/operations/op1/stop'))
    await until(() => a.button('Stopping…') !== undefined)

    // The stream replays the turn's history, goes live, then the durable end.
    const stream = a.sources.findLast((s) => s.param('thread_id') === 't1')
    if (stream === undefined) throw new Error('no stream was opened')
    await act(async () => {
      stream.durable(5, 'OperationCreated', 'op1', { kind: 'PlannerTurn', status_kind: 'Pending', cancel_requested: false })
      stream.durable(6, 'OperationStarted', 'op1', { status_kind: 'Running', cancel_requested: false })
      stream.caughtUp(6)
      stream.durable(7, 'OperationCancellationRequested', 'op1', { status_kind: 'Running', cancel_requested: true })
      stream.durable(8, 'OperationCancelled', 'op1', { status_kind: 'Cancelled', cancel_requested: true })
    })
    await until(() => a.button('Send') !== undefined)
    expect(a.button('Stop')).toBeUndefined()
    expect(a.container.textContent).toContain('Stopped')
  })
})

describe('a stop the daemon could not carry out', () => {
  it('shows why and can be asked again, even though the request is durable', async () => {
    let stops = 0
    const a = (app = await startApp('/projects/p1/threads/t1', {
      ...DAEMON,
      'POST /api/operations/op1/stop': () => {
        stops += 1
        return Response.json(
          { code: 'PROCESS_TERMINATION_FAILED', message: 'the tree could not be terminated' },
          { status: 500 },
        )
      },
    }))
    await until(() => a.button('Stop') !== undefined)
    await act(async () => a.button('Stop')?.click())

    // The request was recorded before termination failed, so the stream
    // says a stop was asked for; the turn is still running.
    const stream = a.sources.findLast((s) => s.param('thread_id') === 't1')
    if (stream === undefined) throw new Error('no stream was opened')
    await act(async () => {
      stream.durable(5, 'OperationCreated', 'op1', { kind: 'PlannerTurn', status_kind: 'Pending', cancel_requested: false })
      stream.durable(6, 'OperationStarted', 'op1', { status_kind: 'Running', cancel_requested: false })
      stream.durable(7, 'OperationCancellationRequested', 'op1', { status_kind: 'Running', cancel_requested: true })
      stream.caughtUp(7)
    })

    await until(() => a.button('Stop again') !== undefined)
    expect(a.button('Stop again')?.disabled).toBe(false)
    expect(a.container.textContent).toContain('PROCESS_TERMINATION_FAILED')

    await act(async () => a.button('Stop again')?.click())
    await until(() => stops === 2)
  })
})

describe('Codex replies', () => {
  it('draws a streamed reply and its tool call once when the durable entries arrive', async () => {
    const list: ThreadEntry[] = [userEntry('u1', 'read the plan')]
    const a = app = await startApp('/projects/p1/threads/t1', {
      ...answers({ operations: [runningOperation()] }),
      'GET /api/threads/t1': { ...threadFixture, harness: 'codex' },
      'GET /api/threads/t1/entries': () => Response.json(list),
    })
    await until(() => a.sources.some((s) => s.param('thread_id') === 't1'))
    const stream = a.sources.find((s) => s.param('thread_id') === 't1')!
    await act(async () => stream.caughtUp(0))
    await act(async () => stream.emit('delta', JSON.stringify({ op: 'op1', text: 'Reading the plan.' })))
    await act(async () => stream.emit('tool', JSON.stringify({
      op: 'op1', id: 'c', tool: 'workspace_get', kind: 'other', title: 'workspace_get', target: null,
      lines: null, status: 'completed', started_at: '2026-10-31T10:00:00Z',
    })))
    await until(() => a.text().includes('Reading the plan.'))
    await act(async () => {
      const message = agentEntry('a1', 'Reading the plan.')
      const call = toolCardEntry('e-c', 'workspace_get', toolCardFixture({ id: 'c', target: null }))
      list.push(message, call)
      stream.durable(1, 'ThreadEntryAppended', 'op1', { ordinal: message.ordinal, kind: message.kind })
      stream.durable(2, 'ThreadEntryAppended', 'op1', { ordinal: call.ordinal, kind: call.kind })
    })
    await until(() => a.container.querySelector('[data-entry-kind="tool"]') !== null)
    await act(async () => new Promise((resolve) => setTimeout(resolve, 50)))
    const count = (text: string) => (a.container.textContent?.split(text).length ?? 1) - 1
    expect(count('Reading the plan.')).toBe(1)
    expect(a.container.querySelectorAll('[data-entry-kind="tool"]')).toHaveLength(1)
    expect(count('workspace_get')).toBe(1)
  })
})

describe('the NYLRA activity tail', () => {
  const tail = (a: TestApp) => a.container.querySelector('[data-activity-tail]')
  const header = (a: TestApp) => a.container.querySelector('[aria-live="polite"] svg[data-activity]')
  const open = async (extra: Record<string, unknown> = {}, operations = [runningOperation()]) => {
    const a = app = await startApp('/projects/p1/threads/t1', { ...answers({ operations }), ...extra } as never)
    await until(() => a.sources.some((s) => s.param('thread_id') === 't1'))
    const stream = a.sources.find((s) => s.param('thread_id') === 't1')!
    await act(async () => stream.caughtUp(0))
    return { a, stream }
  }
  const tool = (status: string) => JSON.stringify({
    op: 'op1', id: 'c', tool: 'Bash', kind: 'execute', title: 'Run tests', target: null,
    lines: null, status, started_at: '2026-10-31T10:00:00Z',
  })

  it('shows one live tail through thinking, tools and writing, with the same state in the header', async () => {
    const { a, stream } = await open()
    await until(() => tail(a)?.querySelector('svg[data-activity="thinking"]') != null)
    expect(tail(a)?.querySelectorAll('svg[data-activity]')).toHaveLength(1)
    expect(tail(a)?.querySelector('svg')?.getAttribute('width')).toBe('33')
    expect(a.container.textContent).not.toContain('Thinking…')
    await act(async () => stream.emit('tool', tool('in_progress')))
    await until(() => tail(a)?.querySelector('svg')?.getAttribute('data-activity') === 'tool')
    expect(header(a)?.getAttribute('data-activity')).toBe('tool')
    await act(async () => stream.emit('tool', tool('completed')))
    await act(async () => stream.emit('delta', JSON.stringify({ op: 'op1', text: 'Reading the plan.' })))
    await until(() => tail(a)?.querySelector('svg')?.getAttribute('data-activity') === 'writing')
    expect(tail(a)?.querySelectorAll('svg[data-activity]')).toHaveLength(1)
    expect((a.container.textContent?.split('Reading the plan.').length ?? 1) - 1).toBe(1)
  })

  it('keeps the approval actions and warning beside the waiting hourglass', async () => {
    const options = [{ option_id: 'allow', name: 'Allow once', kind: 'allow_once' }]
    const asked = { ...entryOfKind('permission1', 'PermissionAsked', 'Run a command'), card: { request_id: 'r1', options } }
    const request = { request_id: 'r1', thread_id: 't1', agent: 'work', title: 'Run a command', options, asked_at: '2026-11-01T12:00:00Z' }
    const { a } = await open({
      'GET /api/threads/t1/entries': [userEntry('u1', 'go'), asked],
      'GET /api/aylul/permissions': [request],
    })
    await until(() => tail(a)?.querySelector('svg')?.getAttribute('data-activity') === 'waiting')
    expect(a.button('Allow once')).toBeDefined()
    expect(a.text()).toContain('Run a command')
    expect(tail(a)?.querySelectorAll('svg[data-activity]')).toHaveLength(1)
  })

  it('does not celebrate old history', async () => {
    const done = await open({}, [{ ...runningOperation(), status_kind: 'Completed' }])
    expect(tail(done.a)).toBeNull()
    expect(done.a.text()).toContain('Completed')
    app?.unmount()
    const { a, stream } = await open()
    await until(() => tail(a) !== null)
    vi.useFakeTimers()
    try {
      await act(async () => { stream.durable(9, 'OperationCompleted', 'op1', { status_kind: 'Completed', cancel_requested: false }) })
      expect(tail(a)?.querySelector('svg')?.getAttribute('data-activity')).toBe('completed')
      await act(async () => { await vi.advanceTimersByTimeAsync(4400) })
      expect(tail(a)).toBeNull()
      expect(a.text()).toContain('Completed')
    } finally { vi.useRealTimers() }
  })

  it('removes a failure after its interval and never shows a stopped turn as a success', async () => {
    const { a, stream } = await open()
    await until(() => tail(a) !== null)
    vi.useFakeTimers()
    try {
      await act(async () => { stream.durable(9, 'OperationFailed', 'op1', { status_kind: 'Failed', cancel_requested: false }) })
      expect(tail(a)?.querySelector('svg')?.getAttribute('data-activity')).toBe('error')
      await act(async () => { await vi.advanceTimersByTimeAsync(4000) })
      expect(tail(a)).toBeNull()
    } finally { vi.useRealTimers() }
    app?.unmount()
    const stopped = await open()
    await until(() => tail(stopped.a) !== null)
    await act(async () => { stopped.stream.durable(9, 'OperationCancelled', 'op1', { status_kind: 'Cancelled', cancel_requested: true }) })
    await until(() => tail(stopped.a) === null)
    expect(stopped.a.container.querySelector('svg[data-activity="completed"]')).toBeNull()
    expect(stopped.a.text()).toContain('Stopped')
  })
})

describe('an old link', () => {
  const long = (count: number): ThreadEntry[] =>
    Array.from({ length: count }, (_, index) => ({ ...userEntry(`m${index + 1}`, `message ${index + 1}`), ordinal: index + 1 }))
  const openAt = async (hash: string, extra: Record<string, unknown> = {}) => {
    const list = long(250)
    const a = app = await startApp(`/projects/p1/threads/t1${hash}`, { ...answers({ entries: list }), ...extra } as never)
    await until(() => a.container.querySelector('#entry-5') !== null)
    await until(() => a.sources.some((source) => source.param('thread_id') === 't1'))
    const stream = a.sources.find((source) => source.param('thread_id') === 't1')!
    return { a, stream, list }
  }
  afterEach(() => { app?.unmount(); app = null })

  it('plus a live append leaves the reader anchored and Latest returns to the head', async () => {
    const { a, stream, list } = await openAt('#entry-5')
    await act(async () => stream.caughtUp(0))
    await act(async () => new Promise((resolve) => setTimeout(resolve, 80)))
    expect(a.button('Jump to latest message')).toBeDefined()
    expect(a.button('Load newer messages')).toBeDefined()
    a.urls.length = 0
    list.push({ ...userEntry('m251', 'message 251'), ordinal: 251 })
    await act(async () => stream.durable(1, 'ThreadEntryAppended', null, { ordinal: 251, kind: 'UserMessage' }))
    await act(async () => new Promise((resolve) => setTimeout(resolve, 120)))
    // Only the announced head moved: nothing was read and the anchor stayed.
    expect(a.urls.filter((url) => url.includes('/entries/page'))).toEqual([])
    expect(a.container.querySelector('#entry-5')).not.toBeNull()
    expect(a.container.querySelector('#entry-251')).toBeNull()
    await act(async () => a.button('Jump to latest message')!.click())
    await until(() => a.container.querySelector('#entry-251') !== null)
    await until(() => a.button('Jump to latest message') === undefined)
  })

  it('shows the way back to a request waiting beyond the shown range', async () => {
    const waiting = { request_id: 'r9', thread_id: 't1', agent: 'work', title: 'Run it', options: [], asked_at: '2026-11-01T12:00:00Z' }
    const { a, stream } = await openAt('#entry-5', {
      'GET /api/threads/t1/operations': [runningOperation()],
      'GET /api/aylul/permissions': [waiting],
    })
    await act(async () => stream.caughtUp(1))
    await until(() => a.text().includes('A request is waiting for you in the latest messages.'))
    // The way back wears the conversation's current activity: the request that waits.
    expect(a.button('Jump to latest message')?.querySelector('svg[data-activity="waiting"]')).not.toBeNull()
  })

  it('a conversation read at its end has no way back to offer', async () => {
    const a = app = await startApp('/projects/p1/threads/t1', answers({ entries: long(30) }))
    await until(() => a.text().includes('message 30'))
    expect(a.button('Jump to latest message')).toBeUndefined()
  })
})
