// @vitest-environment happy-dom
// One job: whose decision a task's finished result waits for, and where the page sends them to take it.

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { Person } from '@/api/person'
import type { Attempt, Confirmation, TaskRun } from '@/api/runs'
import type { StandingWaiting } from '@/api/standing'
import type { Plan } from '@/api/workflows'
import { attemptFixture, planFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { reading, stands, task, waits } from '@/test/standing-fixtures'
import { startApp, type TestApp, typeInto, until } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null })

const busy = { clash: [], allowed: false, code: 'task_busy', reason: 'the task already has an attempt that can still write' }
const passed: Confirmation = { state: 'passed', head: '123abcd89', waiting_for: null, checked_commit: 'same' }
const committed = (extra: Partial<Attempt> = {}) => attemptFixture({ state: 'committed', commit: '123abcd89', report: 'Kept.', ...extra })
const taskRun = (extra: Partial<TaskRun> = {}): TaskRun => ({
  task: 1, author_waiting: true, confirmation: passed, done: false, done_at: null, done_by: null, stands_over: null,
  no_longer_holds: false, done_reason: null, needs: [], set_aside: null, start: busy, executor: null, latest: committed(), ...extra,
})
/** An agent of the person's own wrote the plan, so no Planner of ours hears of its results. */
const external: Partial<Plan> = { written_by: { kind: 'external', grant_id: 'g1' } }
const result = (workId: string | null, over: Partial<StandingWaiting> = {}) =>
  waits('result', 'Login', { agent: 'Executor', at: { ...task(1), work_id: workId }, ...over })

async function open(run: TaskRun, waiting: StandingWaiting[] = [], plan: Partial<Plan> = external, language: 'en' | 'ar' = 'en') {
  const person: Person = { name: null, aylul_calls_me: null, language, theme: 'system', updated_at: null }
  app = await startApp('/projects/p1/workflows/w1/versions/1/tasks/1', {
    ...answers({ taskRun: run, plan: planFixture(plan), person }),
    'GET /api/standing': reading([stands({ id: 'p1', name: 'Shop' }, { waiting })]),
  }, person)
  const page = app
  await until(() => page.container.querySelector('header h1') !== null)
  return page
}
const press = (element: HTMLElement | null | undefined) => act(async () => { element?.click() })
const header = () => document.querySelector<HTMLElement>('header:has(h1)')!
const review = () => document.querySelector<HTMLAnchorElement>('[data-decide]')
const reason = () => header().querySelector('textarea')

it.each([
  ['en', 'A finished result waits for your decision.', ['external author', 'can still write', 'Try again']],
  ['ar', 'نتيجة مكتملة تنتظر قرارك.', ['كاتبها الخارجي', 'لم تنتهِ بعد', 'can still write', 'أعد المحاولة']],
] as const)('says in %s that a result nobody else hears of is the person\'s, and opens it where it is decided', async (language, yours, gone) => {
  const page = await open(taskRun({ latest: committed({ workspace_id: 'w9' }) }), [result('w9')], external, language)
  await until(() => header().textContent.includes(yours))
  for (const words of gone) expect(header().textContent).not.toContain(words)
  expect(review()?.getAttribute('href')).toBe('/projects/p1/works/w9')
  expect(header().querySelectorAll('a[href="/projects/p1/works/w9"]')).toHaveLength(1)
  // One place to decide: the done mark is given there.
  expect(page.button('Mark done') ?? page.button('وضع علامة مكتملة')).toBeUndefined()
  expect(reason()).toBeNull()
})

it('a result in the person\'s own folder is decided here, and another try waits for that', async () => {
  const page = await open(taskRun(), [result(null)])
  await until(() => header().textContent.includes('A finished result waits for your decision.'))
  expect(header().textContent).toContain('Another try can start once this result is decided.')
  expect(page.button('Try again')).toBeUndefined()
  expect(page.button('Mark done')).toBeDefined()
  expect(review()).toBeNull()
})

it('a result its Planner hears of is not called the person\'s', async () => {
  await open(taskRun({ author_waiting: false, latest: committed({ workspace_id: 'w9' }) }), [], {})
  await until(() => header().textContent.includes("Waiting for the Planner's judgment"))
  expect(header().textContent).not.toContain('your decision')
  expect(review()?.getAttribute('href')).toBe('/projects/p1/works/w9')
})

it('names no judge while the checks of a result still run', async () => {
  await open(taskRun({ author_waiting: false, confirmation: { ...passed, state: 'running' } }), [], {})
  await until(() => header().textContent.includes('Another try can start once this result is decided.'))
  expect(header().textContent).not.toContain("Waiting for the Planner's judgment")
})

it('names no Planner for a plan that an outside agent wrote', async () => {
  await open(taskRun())
  await until(() => header().textContent.includes('Another try can start once this result is decided.'))
  expect(header().textContent).not.toContain('Planner')
})

it('a done task whose files have not come in says so and leads to them', async () => {
  const page = await open(taskRun({ done: true, done_at: '2026-11-08T11:00:00Z', done_by: 'person', stands_over: 'passed',
    latest: committed({ workspace_id: 'w9' }) }), [result('w9')])
  await until(() => header().textContent.includes('Its files are not in your folder yet. The decision is yours.'))
  expect(review()?.getAttribute('href')).toBe('/projects/p1/works/w9')
  expect(page.button('Mark not done')).toBeDefined()
})

it('another task\'s result says nothing here', async () => {
  await open(taskRun(), [result('w9', { at: { ...task(2), work_id: 'w9' } })])
  await until(() => header().textContent.includes('Another try can start once this result is decided.'))
  expect(header().textContent).not.toContain('your decision')
  expect(review()).toBeNull()
})

it('asks for a reason only once the done mark was pressed, and leaves the keyboard where it was', async () => {
  const page = await open(taskRun(), [result(null)])
  await until(() => page.button('Mark done') !== undefined)
  expect(reason()).toBeNull()
  await press(page.button('Mark done'))
  await until(() => document.activeElement === reason() && reason() !== null)
  typeInto(reason()!, 'Read it myself')
  await act(async () => { reason()!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })) })
  await until(() => reason() === null && document.activeElement === page.button('Mark done'))
  expect(page.bodies.some(body => typeof body === 'object' && body !== null && 'done' in body)).toBe(false)
  // What was written is not lost by a look elsewhere.
  await press(page.button('Mark done'))
  await until(() => reason()?.value === 'Read it myself')
})
