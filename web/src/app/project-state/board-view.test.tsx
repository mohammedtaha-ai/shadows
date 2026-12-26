// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { Person } from '@/api/person'
import type { BoardTask, ProjectBoard } from '@/api/project-board'
import type { ProjectStateView } from '@/api/project-state'
import { answers } from '@/test/fake-daemon'
import { at } from '@/test/standing-fixtures'
import { type TestApp, startApp, until } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null })

const state: ProjectStateView = {
  project_id: 'p1', stage: 'plans', map_revision: 5, missing: [], parts: [], parts_more: 0,
  unassigned: [], unassigned_more: 0, gaps: [], gaps_more: 0,
}
const task = (number: number) => at({ workflow_id: 'w1', version: 2, task: number })
const boardOf = (over: Partial<ProjectBoard> = {}): ProjectBoard => ({
  read_at: 0, unread: [], tasks_unread: 0, unread_tasks: [], worst: null, others: 0, no_longer_holds: [], no_longer_holds_more: 0,
  never_proved: [], never_proved_more: 0, outcomes: { proven: 0, done_not_proved: 0, at_work: 0, not_begun: 0, unread: 0 }, ...over,
})
const row = (over: Partial<BoardTask>): BoardTask => ({
  title: 'Orders', state: 'not_checked', check: null, item: null, why: null, why_more: 0, done_by: 'planner', at: task(1), ...over,
})
const arabic: Person = { name: null, aylul_calls_me: null, language: 'ar', theme: 'system', updated_at: null }
const open = (board: () => ProjectBoard | Response, person?: Person) =>
  startApp('/projects/p1/state', { ...answers(person === undefined ? {} : { person }), 'GET /api/projects/p1/state': state,
    'GET /api/projects/p1/board': () => { const out = board(); return out instanceof Response ? out : Response.json(out) } }, person)
const section = (a: TestApp) => a.container.querySelector<HTMLElement>('[data-board]')!
const reads = (a: TestApp) => a.calls.filter(call => call === 'GET /api/projects/p1/board').length

it.each([['en', 'Level 3'], ['ar', 'المستوى ٣']])('links a checked outcome to its own conditions in %s', async (lang, label) => {
  const a = app = await open(() => boardOf({
    outcomes: { proven: 1, done_not_proved: 0, at_work: 0, not_begun: 0, unread: 0 },
    linked_outcomes: [{ outcome_id: 'orders', title: 'Retry الطلب', lines: 2 }],
  }), lang === 'ar' ? arabic : undefined)
  await until(() => section(a)?.textContent!.includes(label))
  const link = section(a).querySelector('a[href*="outcome=orders"]')
  expect(link?.textContent).toBe('Retry الطلب')
  expect(link?.parentElement?.textContent).not.toContain('{n}')
})

it('says the worst thing first, with the way to it, whatever went well', async () => {
  const a = app = await open(() => boardOf({
    worst: { kind: 'done_not_passed', title: 'Retry an order', at: task(4) }, others: 3,
    never_proved: [row({ title: 'Retry an order', state: 'failed', item: 'A retry makes one order', at: task(4) })],
    outcomes: { proven: 9, done_not_proved: 1, at_work: 0, not_begun: 0, unread: 0 },
  }))
  await until(() => section(a)?.textContent!.includes('Retry an order'))
  const text = section(a).textContent!
  expect(text.indexOf('a check of it did not pass')).toBeLessThan(text.indexOf('Proven'))
  expect(section(a).querySelector('[data-worst] a')!.getAttribute('href')).toBe('/projects/p1/workflows/w1/versions/2/tasks/4')
  expect(text).toContain('Other things in the way: 3')
  expect(section(a).querySelector('[data-outcomes="proven"]')!.textContent).toContain('9')
  expect(section(a).querySelector('[data-outcomes="done_not_proved"]')!.textContent).toContain('1')
  expect(text).not.toContain('%')
})

it('says what could not be read before anything else, and never that all is well', async () => {
  const a = app = await open(() => boardOf({
    unread: [{ part: 'proofs', reason: 'it took longer than 2 seconds' }, { part: 'questions', reason: 'locked' }],
    tasks_unread: 3, unread_tasks: [{ title: 'Pay an order', at: task(6) }], outcomes: { proven: 1, done_not_proved: 0, at_work: 0, not_begun: 0, unread: 2 },
  }))
  await until(() => section(a)?.textContent!.includes('Could not be read'))
  const text = section(a).textContent!
  expect(text).toContain('whether finished tasks still hold, questions')
  expect(text).toContain('compared with the files: 3')
  // The tasks are named, with the way to each, and those left out are counted.
  expect(section(a).querySelector('a[href="/projects/p1/workflows/w1/versions/2/tasks/6"]')!.textContent).toBe('Pay an order')
  expect(text).toContain('2 more')
  expect(text).not.toContain('Nothing stands in the way')
  expect(text.indexOf('Could not be read')).toBeLessThan(text.indexOf('Nothing was found in what could be read'))
  expect(section(a).querySelector('[data-outcomes="unread"]')!.textContent).toContain('2')
  const before = reads(a)
  act(() => a.button('Read again')!.click())
  await until(() => reads(a) === before + 1)
})

it('says one line of a project with nothing in it yet, and draws no empty list', async () => {
  const a = app = await open(() => boardOf())
  await until(() => section(a)?.textContent!.includes('Nothing stands in the way'))
  expect(section(a).querySelectorAll('p')).toHaveLength(1)
  expect(section(a).querySelectorAll('h3, ul, dl')).toHaveLength(0)
})

it('keeps the rest of the page when the board itself cannot be read', async () => {
  const a = app = await open(() => Response.json({ code: 'INTERNAL', message: 'broken' }, { status: 500 }))
  await until(() => a.text().includes('What stands in the way could not be read.'))
  expect(a.text()).toContain('Stage: plans')
  expect(a.text()).not.toContain('Nothing stands in the way')
})

it('tells what was proved once apart from what never was, in Arabic', async () => {
  const a = app = await open(() => boardOf({
    no_longer_holds: [
      row({ title: 'الدفع', state: 'failed', at: task(1), check: { id: 'unit', ran: 'recheck', at: '2026-12-24T09:30:00Z', commit: 'abc' } }),
      row({ title: 'الطلبات', state: 'needs_recheck', why: { kind: 'dependency', path: 'package.json' }, why_more: 2, at: task(2) }),
    ],
    never_proved: [row({ title: 'السلة', done_by: 'person', item: 'الصفحة سريعة', at: task(3) })], never_proved_more: 4,
  }), arabic)
  await until(() => section(a)?.textContent!.includes('ما يعيق المشروع') && section(a).textContent!.includes('السلة'))
  const held = section(a).querySelector('section[aria-label="كان مثبتًا ولم يعد كذلك"]')!
  expect(held.querySelectorAll('li')).toHaveLength(2)
  expect(held.textContent).toContain('لم تنجح في آخر إعادة فحص')
  expect(held.querySelector('li')!.textContent).toMatch(/الفحص unit، في إعادة فحص المشروع، .*2026/)
  expect(held.textContent).toContain('package.json')
  const never = section(a).querySelector('section[aria-label="عُلّم مكتملًا ولم يثبت"]')!
  // The person's own word is told as theirs, and never as a proof.
  expect(never.textContent).toContain('علّمتها أنت مكتملة، ولم يثبتها شيء.')
  expect(never.textContent).toContain('الصفحة سريعة')
  expect(never.textContent).toContain('4 غيرها')
})

it('asks again when something of the project moves, and not for every line an agent writes', async () => {
  let asked = false
  const a = app = await open(() => boardOf(asked ? {} : { worst: { kind: 'question', title: 'Which currency?', at: at({ thread_id: 't1' }) } }))
  const stream = () => a.sources.filter(source => source.url.includes('/projects/p1/events'))[0]
  await until(() => section(a)?.textContent!.includes('Which currency?') && stream() !== undefined)
  act(() => stream()!.caughtUp(0))
  await act(async () => { await new Promise(resolve => setTimeout(resolve, 30)) })
  const before = reads(a)
  act(() => stream()!.durable(1, 'ThreadEntryAppended', 't1', { ordinal: 3 }))
  await act(async () => { await new Promise(resolve => setTimeout(resolve, 30)) })
  expect(reads(a)).toBe(before)
  asked = true
  act(() => stream()!.durable(2, 'PersonQuestionChanged', null, { project_id: 'p1' }))
  await until(() => section(a).textContent!.includes('Nothing stands in the way now.'))
})
