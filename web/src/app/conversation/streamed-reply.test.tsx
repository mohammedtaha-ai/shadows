// @vitest-environment happy-dom
//
// A reply streamed into a long thread: the thread's entries (a plan's graph,
// long markdown) are drawn once, not again for every delta.

import { act } from 'react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { ThreadEntry } from '@/api/threads'
import {
  agentEntry,
  entryOfKind,
  planFixture,
  planViewEntry,
  runningOperation,
  toolCardEntry,
  toolCardFixture,
  userEntry,
} from '@/test/contract-fixtures'
import { answers, entryPageOf } from '@/test/fake-daemon'
import { type TestApp, startApp, until } from '@/test/test-app'

const drawn = vi.hoisted(() => new Map<string, number>())

vi.mock('./entry', async (original) => {
  const actual = await original<typeof import('./entry')>()
  function Entry(props: Parameters<typeof actual.Entry>[0]) {
    drawn.set(props.entry.id, (drawn.get(props.entry.id) ?? 0) + 1)
    return <actual.Entry {...props} />
  }
  return { ...actual, Entry }
})

let open: TestApp | null = null
afterEach(() => {
  open?.unmount()
  open = null
  drawn.clear()
})

const LONG = Array.from(
  { length: 40 },
  (_, i) => `## Part ${i}\n\nA paragraph with **bold**, \`code\` and a [link](https://example.com).\n\n- one\n- two`,
).join('\n\n')

describe('a streamed reply', () => {
  it('draws the plan card and the long markdown once while many deltas arrive', async () => {
    const entries = [
      userEntry('u1', 'show me the plan'),
      planViewEntry('v1', 'Plan v1', 'w1'),
      entryOfKind('a1', 'AgentMessage', LONG),
      userEntry('u2', 'and now?'),
    ]
    open = await startApp(
      '/projects/p1/threads/t1',
      answers({ entries, plan: planFixture(), operations: [runningOperation()] }),
    )
    const app = open
    await until(() => app.container.querySelector('[data-plan-card="w1"] .react-flow__node') !== null)
    await until(() => app.sources.some((s) => s.param('thread_id') === 't1'))
    const stream = app.sources.find((s) => s.param('thread_id') === 't1')
    if (stream === undefined) throw new Error('no stream was opened for t1')
    await act(async () => stream.caughtUp(0))
    await until(() => app.container.textContent?.includes('Thinking') === true)

    const before = { plan: drawn.get('v1'), markdown: drawn.get('a1') }
    for (let i = 0; i < 100; i += 1) {
      await act(async () => {
        stream.emit('delta', JSON.stringify({ op: 'op1', text: `word${i} ` }))
        await new Promise((resolve) => setTimeout(resolve, 0))
      })
    }
    await until(() => app.container.textContent?.includes('word99') === true)

    expect(before.plan).toBeGreaterThan(0)
    expect(drawn.get('v1')).toBe(before.plan)
    expect(drawn.get('a1')).toBe(before.markdown)
  })

  it('a written tool call stays between the paragraphs while the turn streams on', async () => {
    const list: ThreadEntry[] = [userEntry('u1', 'read the plan')]
    open = await startApp('/projects/p1/threads/t1', {
      ...answers({ operations: [runningOperation()] }),
      'GET /api/threads/t1/entries': () => Response.json(list),
    })
    const app = open
    await until(() => app.sources.some((s) => s.param('thread_id') === 't1'))
    const stream = app.sources.find((s) => s.param('thread_id') === 't1')
    if (stream === undefined) throw new Error('no stream was opened for t1')
    await act(async () => stream.caughtUp(0))
    const delta = (text: string) =>
      act(async () => stream.emit('delta', JSON.stringify({ op: 'op1', text })))
    // Core writes the message, then the call, each announced as it lands.
    const write = (seq: number, entry: ThreadEntry) =>
      act(async () => {
        list.push(entry)
        stream.durable(seq, 'ThreadEntryAppended', 'op1', { ordinal: entry.ordinal, kind: entry.kind })
      })
    const group = () => app.container.querySelector('[data-entry-kind="tool"]')

    await delta('First paragraph.')
    await write(1, agentEntry('a1', 'First paragraph.'))
    await act(async () =>
      stream.emit('tool', JSON.stringify({
        op: 'op1', id: 'b', tool: 'Read', kind: 'read', title: 'Read b.ts', target: 'b.ts',
        lines: null, status: 'completed', started_at: '2026-10-31T10:00:00Z',
      })),
    )
    await write(2, toolCardEntry('e-b', 'Read b.ts', toolCardFixture({ id: 'b', target: 'b.ts' })))
    await until(() => group() !== null)
    await delta('Second paragraph.')
    await until(() => app.text().includes('Second paragraph.'))
    // Give the list every chance to refetch and redraw.
    await act(async () => new Promise((resolve) => setTimeout(resolve, 50)))

    const tool = group()
    expect(tool).not.toBeNull()
    expect(tool?.textContent).toContain('Read b.ts')
    const first = [...app.container.querySelectorAll('li')].find((li) => li.textContent?.includes('First paragraph.'))
    const second = [...app.container.querySelectorAll('li')].find((li) => li.textContent?.includes('Second paragraph.'))
    if (tool === null || first === undefined || second === undefined) throw new Error('a row is missing')
    expect(first.compareDocumentPosition(tool) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(tool.compareDocumentPosition(second) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(first).not.toBe(second)
  })

  it('a late page cannot settle an unfinished handoff', async () => {
    const list: ThreadEntry[] = [{ ...userEntry('u1', 'go on'), ordinal: 1 }]
    const gates: (Promise<void> | null)[] = []
    let reads = 0
    open = await startApp('/projects/p1/threads/t1', {
      ...answers({ operations: [runningOperation()] }),
      'GET /api/threads/t1/entries': () => Response.json(list),
      'GET /api/threads/t1/entries/page': async (request: Request) => {
        const snapshot = entryPageOf(list, new URL(request.url).searchParams)
        await gates[reads++]
        return Response.json(snapshot)
      },
    })
    const app = open
    await until(() => app.sources.some((s) => s.param('thread_id') === 't1'))
    const stream = app.sources.find((s) => s.param('thread_id') === 't1')
    if (stream === undefined) throw new Error('no stream was opened for t1')
    await until(() => reads === 1)
    let first!: () => void, second!: () => void
    gates[1] = new Promise<void>((resolve) => { first = resolve })
    gates[2] = new Promise<void>((resolve) => { second = resolve })
    const wait = (ms: number) => act(async () => { await new Promise((resolve) => setTimeout(resolve, ms)) })
    // Caught up: a head read begins and is held.
    await act(async () => stream.caughtUp(0))
    await until(() => reads === 2)
    await act(async () => stream.emit('delta', JSON.stringify({ op: 'op1', text: 'Partial words' })))
    await until(() => app.text().includes('Partial words'))
    // The turn ends while that read is still in the air.
    await act(async () => stream.durable(5, 'OperationStatusChanged', 'op1', { status_kind: 'Completed', cancel_requested: false }))
    first()
    await until(() => reads === 3)
    await wait(30)
    // The late answer began before the end: the reply is still shown.
    expect(app.text()).toContain('Partial words')
    second()
    await until(() => !app.text().includes('Partial words'))
  })

  it('a 201-entry turn is read in pages and its streamed text stays once', async () => {
    const list: ThreadEntry[] = [{ ...userEntry('u0', 'write a lot'), ordinal: 1 }]
    open = await startApp('/projects/p1/threads/t1', {
      ...answers({ operations: [runningOperation()] }),
      'GET /api/threads/t1/entries': () => Response.json(list),
    })
    const app = open
    await until(() => app.sources.some((s) => s.param('thread_id') === 't1'))
    const stream = app.sources.find((s) => s.param('thread_id') === 't1')
    if (stream === undefined) throw new Error('no stream was opened for t1')
    await act(async () => stream.caughtUp(0))
    await act(async () => new Promise((resolve) => setTimeout(resolve, 80)))
    app.urls.length = 0
    app.calls.length = 0
    await act(async () => stream.emit('delta', JSON.stringify({ op: 'op1', text: 'Closing remark' })))
    await act(async () => {
      for (let i = 0; i < 201; i += 1) {
        const ordinal = i + 2
        list.push(i === 200
          ? { ...agentEntry('last', 'Closing remark'), ordinal }
          : { ...userEntry(`n${i}`, `note ${i}`), ordinal })
        stream.durable(i + 1, 'ThreadEntryAppended', 'op1', { ordinal, kind: i === 200 ? 'AgentMessage' : 'UserMessage' })
      }
    })
    await until(() => app.urls.filter((url) => url.includes('entries/page?')).length >= 2)
    await act(async () => stream.durable(300, 'OperationStatusChanged', 'op1', { status_kind: 'Completed', cancel_requested: false }))
    await until(() => app.container.querySelector('#entry-202') !== null)
    await until(() => app.text().split('Closing remark').length === 2)
    await act(async () => new Promise((resolve) => setTimeout(resolve, 120)))
    expect(app.text().split('Closing remark')).toHaveLength(2)
    const reads = app.urls.filter((url) => url.includes('/entries/page?')).slice(0, 2)
    expect(reads).toEqual([
      'GET /api/threads/t1/entries/page?limit=200&after=1',
      'GET /api/threads/t1/entries/page?limit=200&after=201',
    ])
    expect(app.calls).not.toContain('GET /api/threads/t1/entries')
  })
})
