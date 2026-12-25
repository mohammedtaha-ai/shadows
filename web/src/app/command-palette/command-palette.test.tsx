// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { DecisionRecord } from '@/api/design'
import type { Galaxy } from '@/api/galaxy'
import { projectFixture, threadFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { dialogButton, startApp, typeInto, until, type TestApp } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null; localStorage.clear() })

it('Ctrl+K finds a conversation of another project by part of its Arabic title, and Enter opens it', async () => {
  const second = { ...projectFixture, id: 'p2', slug: 'second', name: 'Second' }
  app = await startApp('/projects/p1/workspace', { ...answers(), 'GET /api/projects': [projectFixture, second],
    'GET /api/projects/p2/threads': [{ ...threadFixture, id: 't2', project_id: 'p2', title: 'نظام بلاغات البلدية' }], 'GET /api/projects/p2/workflows': [] })
  act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', code: 'KeyK', ctrlKey: true })) })
  const input = () => document.querySelector<HTMLInputElement>('[role="dialog"] input')
  await until(() => input() !== null)
  typeInto(input()!, 'بلاغ')
  await until(() => document.querySelector('[cmdk-item][data-selected="true"]')?.textContent?.includes('نظام بلاغات') === true)
  act(() => { input()!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })) })
  await until(() => app!.path() === '/projects/p2/threads/t2')
  expect(document.querySelector('[role="dialog"] input')).toBeNull()
})

const press = () => act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', code: 'KeyK', ctrlKey: true })) })
const input = () => document.querySelector<HTMLInputElement>('[role="dialog"] input')
const found = () => [...document.querySelectorAll('[cmdk-item]')].map(item => item.textContent)
const chosen = () => document.querySelector('[cmdk-item][data-selected="true"]')?.textContent
const enter = () => act(() => { input()!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })) })

it('at / it offers the places of the project the new session is for, and no project’s on a page about none', async () => {
  const second = { ...projectFixture, id: 'p2', slug: 'second', name: 'Second' }
  localStorage.setItem('shadows.last-project', 'p2')
  app = await startApp('/', { ...answers(), 'GET /api/projects': [projectFixture, second],
    'GET /api/projects/p2/threads': [], 'GET /api/projects/p2/workflows': [] })
  await until(() => app!.button('Project: Second') !== undefined)
  press()
  await until(() => input() !== null)
  typeInto(input()!, 'galaxy')
  await until(() => found().length === 1 && chosen() === 'Galaxy')
  enter()
  await until(() => app!.path() === '/projects/p2/galaxy')
  app.unmount()

  app = await startApp('/projects', { ...answers(), 'GET /api/projects': [projectFixture, second],
    'GET /api/projects/p2/threads': [], 'GET /api/projects/p2/workflows': [] })
  press()
  await until(() => input() !== null)
  typeInto(input()!, 'galaxy')
  await until(() => found().length === 0)
})

const galaxy: Galaxy = { project: { id: 'p1', name: 'Demo' }, links: [], truncated: false, nodes: [
  { id: 'plan:w1', kind: 'plan', parent: null, progress: null, ref: { workflow_id: 'w1' }, state: 'waiting', title: 'Monthly close' },
  { id: 'task:w1/3', kind: 'task', parent: 'plan:w1', progress: null, ref: { workflow_id: 'w1', version: 1, task: 3 }, state: 'waiting', title: 'Send the invoices' },
] }
const decision: DecisionRecord = { id: 'dec_1', project_id: 'p1', title: 'Invoices are numbered per year', decision: 'Start at 1 every January.', rationale: '', source: 'planner',
  state: 'accepted', version: 1, thread_id: null, entry_ordinal: null, grant_id: null, connection_id: null, created_at: '2026-12-01T00:00:00Z', withdrawn_at: null }
const listing = { state: 'ready', generation: 1, next: null, entries: [
  { path: 'src', kind: 'directory', language: null, excluded_reason: null },
  { path: 'src/invoices.rs', kind: 'file', language: 'rust', excluded_reason: null }] }
const symbols = { index: { state: 'ready' }, more: false, symbols: [{ path: 'src/invoices.rs', name: 'number_invoice', kind: 'function', parent: null, line: 12, end_line: 20,
  signature: 'fn number_invoice()', public: true, test: false, doc: null, matched: 'name', owner: null }] }
const sources = { 'GET /api/conversations/said': { hits: [], next: null }, 'GET /api/projects/p1/galaxy': galaxy, 'GET /api/projects/p1/decisions': [decision],
  'GET /api/projects/p1/code/files': listing, 'GET /api/projects/p1/code/symbols': symbols }

/** Opens the palette on the project's page and types `words`. */
async function searchFor(words: string, given: Parameters<typeof startApp>[1]) {
  app = await startApp('/projects/p1', { ...answers(), ...sources, ...given })
  await until(() => app!.text().includes('Demo'))
  press()
  await until(() => input() !== null)
  typeInto(input()!, words)
}
const down = () => act(() => { input()!.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true })) })
const row = (text: string) => found().findIndex(item => item?.includes(text) === true)

it.each([
  ['task', 'T3 Send the invoices', () => app!.path() === '/projects/p1/workflows/w1/versions/1/tasks/3'],
  ['decision', 'Invoices are numbered per year', () => app!.path() === '/projects/p1/workspace' && window.location.hash === '#decision-dec_1-1'],
  ['file', 'invoices.rssrc/invoices.rs', () => app!.calls.includes('GET /api/projects/p1/code/file')],
  ['symbol', 'number_invoice', () => app!.calls.includes('GET /api/projects/p1/code/file')],
])('a %s of the open project is found by a word of it and opened by the keyboard, with its project named', async (_, name, opened) => {
  await searchFor('invoice', {})
  await until(() => row(name) >= 0)
  expect(found()[row(name)]).toMatch(/Demo$/)
  for (let step = row(name); step > 0; step--) down()
  expect(chosen()).toContain(name)
  enter()
  await until(opened)
})

it('what arrives late goes below what is drawn, and the chosen row stays chosen', async () => {
  let answer: (response: Response) => void = () => {}
  await searchFor('invoice', { 'GET /api/projects/p1/galaxy': () => new Promise<Response>(resolve => { answer = resolve }) })
  await until(() => row('number_invoice') >= 0)
  const before = found()
  down()
  const held = chosen()
  await act(async () => answer(Response.json(galaxy)))
  await until(() => row('T3') >= 0)
  expect(found()).toEqual([...before, expect.stringContaining('T3 Send the invoices')])
  expect(chosen()).toBe(held)
})

it('a source that could not be read is named and asked again, and is never told as nothing found', async () => {
  let up = false
  await searchFor('invoices.rs', { 'GET /api/aylul/agents': { project_id: 'p0', agents: [] }, 'GET /api/projects/p1/galaxy': { ...galaxy, nodes: [] }, 'GET /api/projects/p1/decisions': [],
    'GET /api/projects/p1/code/symbols': { ...symbols, symbols: [] },
    'GET /api/projects/p1/code/files': () => up ? Response.json(listing) : new Response(null, { status: 500 }) })
  await until(() => app!.text().includes('not searched: Files'))
  await until(() => !app!.text().includes('Still searching'))
  expect(found()).toEqual([])
  expect(app!.text()).not.toContain('Nothing holds these words.')
  up = true
  act(() => dialogButton('Retry')!.click())
  await until(() => row('src/invoices.rs') >= 0)
})

const hit = (thread: string, ordinal: number, excerpt: string) => ({ project_id: 'p2', thread_id: thread, title: 'Billing talk', agent: null, ordinal, by: 'person',
  at: '2026-12-01T10:00:00Z', excerpt, marks: [{ start: excerpt.indexOf('numbers'), length: 7 }] })

it('what was said in another project is found by its words, on into the older conversations, and opened at the message', async () => {
  const said = (request: Request) => Response.json(new URL(request.url).searchParams.get('from') === 'older'
    ? { hits: [hit('t9', 40, 'give the numbers a year')], next: null } : { hits: [hit('t8', 3, 'the numbers look wrong')], next: 'older' })
  await searchFor('numbers', { 'GET /api/projects': [projectFixture, { ...projectFixture, id: 'p2', slug: 'second', name: 'Second' }],
    'GET /api/projects/p2/threads': [], 'GET /api/projects/p2/workflows': [], 'GET /api/conversations/said': said })
  await until(() => row('give the numbers a year') >= 0)
  const drawn = found().slice(row('the numbers look wrong'))
  expect(drawn).toEqual([expect.stringContaining('the numbers look wrong'), expect.stringContaining('give the numbers a year')])
  expect(drawn[1]).toMatch(/Second$/)
  expect(document.querySelector('[cmdk-item] mark')?.textContent).toBe('numbers')
  while (chosen()?.includes('give the numbers') !== true) down()
  enter()
  await until(() => app!.path() === '/projects/p2/threads/t9' && window.location.hash === '#entry-40')
})
