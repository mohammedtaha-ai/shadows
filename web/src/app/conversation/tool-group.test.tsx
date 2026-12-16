// @vitest-environment happy-dom
//
// A run of tool calls as one line, opened into framed rows, each opening alone to its command and
// output, read once and only when opened.

import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { RouterProvider, createMemoryHistory, createRootRoute, createRouter } from '@tanstack/react-router'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'
import {
  runningOperation,
  threadFixture,
  toolCardEntry,
  toolCardFixture,
  userEntry,
} from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type Answer, type TestApp, startApp, until } from '@/test/test-app'
import type { ToolCallCard, ToolCallRead } from '@/api/threads'
import type { ToolStep } from './activity-rows'
import { ToolGroup } from './tool-group'

const drawn = vi.hoisted(() => ({ count: 0, hit() { this.count += 1 } }))

vi.mock('./tool-group', async (original) => {
  const actual = await original<typeof import('./tool-group')>()
  const { memo } = await import('react')
  const ToolGroup = memo(function ToolGroup(props: Parameters<typeof actual.ToolGroup>[0]) {
    drawn.hit()
    return <actual.ToolGroup {...props} />
  })
  return { ...actual, ToolGroup }
})

let app: TestApp | null = null
afterEach(() => {
  app?.unmount()
  app = null
  drawn.count = 0
})

const card = (id: string, extra: Partial<ToolCallCard> = {}) =>
  toolCardFixture({ id, target: `${id}.ts`, ...extra })
const read = (id: string, extra: Partial<ToolCallCard> = {}) =>
  toolCardEntry(`e-${id}`, `Read ${id}.ts`, card(id, extra))

// AYLUL's turns fold into no turn box, so its runs keep their own summary line; a Planner's
// runs are the rows of the turn box (turn-box.test.tsx).
async function open(
  entries: ReturnType<typeof read>[],
  url = '/projects/p1/threads/t1',
  extra: Record<string, Answer> = {},
) {
  const routes = answers({ entries: [userEntry('u1', 'go'), ...entries], operations: [runningOperation()] })
  const aylul = { ...threadFixture, harness: 'aylul' }
  routes['GET /api/threads/t1'] = aylul
  routes['GET /api/projects/p1/threads'] = [aylul]
  Object.assign(routes, extra)
  const a = (app = await startApp(url, routes))
  await until(() => a.sources.length > 0)
  act(() => a.pushFrame('caught-up', { seq: 0 }))
  await until(() => a.container.querySelector('[data-entry-kind="tool"]') !== null)
  return a
}

const summary = () => document.querySelector<HTMLButtonElement>('[data-entry-kind="tool"] button[aria-expanded]:not([aria-label])')

describe('a tool group', () => {
  it('a finished group is one closed line with its time, and opens into plain rows', async () => {
    const a = await open([
      read('a'),
      read('b', { started_at: '2026-10-31T10:00:01Z', finished_at: '2026-10-31T10:00:04Z' }),
    ])
    expect(summary()?.textContent).toContain('Read 2 files')
    expect(summary()?.textContent).toContain('4s')
    expect(summary()?.getAttribute('aria-expanded')).toBe('false')
    expect(a.text()).not.toContain('Read a.ts')
    await act(async () => summary()?.click())
    expect(summary()?.getAttribute('aria-expanded')).toBe('true')
    expect(a.text()).toContain('Read a.ts')
    expect(a.text()).toContain('Read b.ts')
    expect(a.text()).not.toMatch(/\b1\.\s/)
  })

  it('a long command keeps its row to one cut line, with the whole of it on hover', async () => {
    const command = 'Run cd /work; git status --short; ' + 'echo "step"; '.repeat(40)
    const a = await open([
      read('a'),
      toolCardEntry('e-b', command, card('b', { tool: 'Bash', kind: 'execute', target: null })),
    ])
    await act(async () => summary()?.click())
    const line = [...a.container.querySelectorAll<HTMLElement>('span[title]')].find((el) =>
      el.title.startsWith('Run cd /work'),
    )
    expect(line?.className).toContain('truncate')
    expect(line?.title).toBe(line?.textContent)
  })

  it('a running group is open, spins, and counts its seconds', async () => {
    const started = new Date(Date.now() - 5000).toISOString()
    const a = await open([
      read('a', { started_at: started, finished_at: started }),
      read('b', { status: 'in_progress', started_at: started, finished_at: started }),
    ])
    expect(summary()?.getAttribute('aria-expanded')).toBe('true')
    expect(a.container.querySelector('.animate-spin')).not.toBeNull()
    const before = summary()?.textContent
    await until(() => summary()?.textContent !== before)
    expect(summary()?.textContent).toMatch(/\d+s/)
  })

  it("a live tool frame draws a running step in its turn's group", async () => {
    const a = await open([read('a')])
    expect(summary()).toBeNull()
    act(() =>
      a.pushFrame('tool', {
        op: 'op1',
        id: 'b',
        tool: 'Read',
        kind: 'read',
        title: 'Read b.ts',
        target: 'b.ts',
        lines: null,
        status: 'in_progress',
        started_at: new Date().toISOString(),
      }),
    )
    await until(() => summary() !== null)
    expect(a.container.querySelectorAll('[data-entry-kind="tool"]')).toHaveLength(1)
    expect(summary()?.textContent).toContain('Read 2 files')
    expect(summary()?.getAttribute('aria-expanded')).toBe('true')
    expect(a.container.querySelector('[aria-label="Running"]')).not.toBeNull()
    expect(a.text()).toContain('Read b.ts')
  })

  it('a failed step is marked failed and the line says how many', async () => {
    const a = await open([read('a'), read('b', { status: 'failed', error: 'no such file' })])
    expect(summary()?.textContent).toContain('1 failed')
    await act(async () => summary()?.click())
    expect(a.container.querySelector('[aria-label="Failed"]')).not.toBeNull()
    expect(a.text()).toContain('failed')
  })

  it('a failed step shows its error under its line, wrapped, and a long one opens with Show all', async () => {
    const long = Array.from({ length: 12 }, (_, i) => `line ${i}`).join('\n')
    const a = await open([
      read('a', { status: 'failed', error: 'short\nerror' }),
      read('b', { status: 'failed', error: long }),
    ])
    await act(async () => summary()?.click())
    const errors = [...a.container.querySelectorAll('pre')]
    expect(errors[0]?.textContent).toBe('short\nerror')
    expect(errors[0]?.className).toContain('whitespace-pre-wrap')
    expect(errors[0]?.className).not.toContain('line-clamp-6')
    expect(errors[1]?.className).toContain('line-clamp-6')
    await act(async () => a.button('Show all')?.click())
    expect(a.container.querySelectorAll('pre')[1]?.className).not.toContain('line-clamp-6')
    expect(a.button('Show less')).toBeDefined()
  })

  it('Copy on a group copies every step\'s line', async () => {
    const writes: string[] = []
    vi.spyOn(navigator, 'clipboard', 'get').mockReturnValue({
      writeText: async (t: string) => {
        writes.push(t)
      },
    } as Clipboard)
    const a = await open([read('a'), read('b')])
    await until(() => a.buttons('Copy').length === 2)
    await act(async () => a.buttons('Copy').at(-1)?.click())
    await until(() => writes.length === 1)
    expect(writes).toEqual(['Read a.ts\nRead b.ts'])
  })

  it("a link to a member's entry opens its group", async () => {
    const entries = [read('a'), read('b')]
    const a = await open(entries, `/projects/p1/threads/t1#entry-${entries[1]?.ordinal}`)
    await until(() => summary()?.getAttribute('aria-expanded') === 'true')
    expect(a.container.querySelector(`#entry-${entries[1]?.ordinal}`)).not.toBeNull()
  })

  it('draws a group once while many deltas arrive', async () => {
    const a = await open([read('a'), read('b')])
    const stream = a.sources.find((s) => s.param('thread_id') === 't1')
    if (stream === undefined) throw new Error('no stream was opened for t1')
    const before = drawn.count
    expect(before).toBeGreaterThan(0)
    for (let i = 0; i < 50; i += 1) {
      await act(async () => {
        stream.emit('delta', JSON.stringify({ op: 'op1', text: `word${i} ` }))
        await new Promise((resolve) => setTimeout(resolve, 0))
      })
    }
    expect(drawn.count).toBe(before)
  })
})

const ran = (extra: Partial<ToolCallRead> = {}): ToolCallRead => ({
  available: true,
  input: 'git status --short',
  input_truncated: false,
  output: ' M src/a.ts',
  output_truncated: false,
  ...extra,
})
const fetches = (a: TestApp, call: string) =>
  a.calls.filter((key) => key === `GET /api/threads/t1/tools/${call}`).length
const details = (a: TestApp, text: string) =>
  a.container.querySelector<HTMLButtonElement>(`button[aria-label$="details: ${text}"]`)

/** Opens the group of `a` and `b` and then `a`'s row, answering `a`'s detail with `detail`. */
async function openRow(detail: ToolCallRead) {
  const a = await open([read('a'), read('b')], undefined, {
    'GET /api/threads/t1/tools/a': detail,
    'GET /api/threads/t1/tools/b': ran(),
  })
  await act(async () => summary()?.click())
  await act(async () => details(a, 'Read a.ts')?.click())
  return a
}

describe("a tool row's detail", () => {
  it('a row opens and closes alone and reads its call once', async () => {
    const a = await openRow(ran())
    await until(() => a.container.querySelector('pre[aria-label="Output"]') !== null)
    expect(details(a, 'Read a.ts')?.getAttribute('aria-expanded')).toBe('true')
    expect(details(a, 'Read b.ts')?.getAttribute('aria-expanded')).toBe('false')
    expect(a.container.querySelectorAll('pre[aria-label="Output"]')).toHaveLength(1)
    await act(async () => details(a, 'Read a.ts')?.click())
    expect(a.container.querySelector('pre[aria-label="Output"]')).toBeNull()
    await act(async () => details(a, 'Read a.ts')?.click())
    await until(() => a.container.querySelector('pre[aria-label="Output"]') !== null)
    expect(fetches(a, 'a')).toBe(1)
    expect(fetches(a, 'b')).toBe(0)
  })

  it('the command shows in a code block above its output', async () => {
    const a = await openRow(ran())
    await until(() => a.container.querySelector('pre[aria-label="Output"]') !== null)
    const command = a.container.querySelector('pre[aria-label="Command"]')
    const output = a.container.querySelector('pre[aria-label="Output"]')
    expect(command?.textContent).toBe('git status --short')
    expect(output?.textContent).toBe(' M src/a.ts')
    expect(command !== null && output !== null && command.compareDocumentPosition(output) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
  })

  it('a cut output says so', async () => {
    const a = await openRow(ran({ output_truncated: true }))
    await until(() => a.text().includes('Output cut; showing its start.'))
    expect(a.text()).not.toContain('Command cut')
  })

  it('a call whose transcript is gone says its details are no longer available', async () => {
    const a = await openRow(ran({ available: false, input: null, output: null }))
    await until(() => a.text().includes('Details are no longer available'))
    expect(a.container.querySelector('pre[aria-label="Output"]')).toBeNull()
  })

  it('a call with no text output says so under its command', async () => {
    const a = await openRow(ran({ output: null }))
    await until(() => a.text().includes('This call has no text output.'))
    expect(a.container.querySelector('pre[aria-label="Command"]')).not.toBeNull()
    expect(a.container.querySelector('pre[aria-label="Output"]')).toBeNull()
  })

  it('reads nothing for a row never opened or still running', async () => {
    const started = new Date().toISOString()
    const a = await open([read('a'), read('b', { status: 'in_progress', started_at: started, finished_at: started })])
    await until(() => summary()?.getAttribute('aria-expanded') === 'true')
    expect(details(a, 'Read a.ts')).not.toBeNull()
    expect(details(a, 'Read b.ts')).toBeNull()
    expect(a.calls.some((key) => key.includes('/tools/'))).toBe(false)
  })
})

it('a row with no source to read from does not open and reads nothing', async () => {
  const step = (key: string): ToolStep => ({
    key, callId: key, ordinal: null, tool: 'Read', kind: 'read', title: `Read ${key}.ts`, sentence: null,
    target: `${key}.ts`, lines: null, status: 'completed', added: null, removed: null, diff: null, error: null,
    startedAt: null, finishedAt: null,
  })
  const asked: string[] = []
  vi.stubGlobal('fetch', async (request: Request) => {
    asked.push(request.url)
    return new Response('no route', { status: 404 })
  })
  const Root = () => (
    <QueryClientProvider client={new QueryClient()}>
      <ToolGroup steps={[step('a'), step('b')]} ordinals="" />
    </QueryClientProvider>
  )
  const router = createRouter({
    routeTree: createRootRoute({ component: Root }),
    history: createMemoryHistory({ initialEntries: ['/'] }),
  })
  const host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)
  await act(async () => { root.render(<RouterProvider router={router} />) })
  await until(() => host.querySelector('button[aria-expanded]') !== null)
  await act(async () => host.querySelector<HTMLButtonElement>('button[aria-expanded]')?.click())
  expect(host.textContent).toContain('Read a.ts')
  expect(host.querySelector('button[aria-label*="details"]')).toBeNull()
  expect(asked).toEqual([])
  act(() => root.unmount())
  host.remove()
  vi.unstubAllGlobals()
})

