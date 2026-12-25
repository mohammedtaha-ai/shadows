// @vitest-environment happy-dom
//
// Where each project is, as its card says it: two that stand differently never read the same, what
// needs the person comes first, and what could not be read is not told as nothing.
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { Person } from '@/api/person'
import { invalidateRecent, type ProjectRecent } from '@/api/recent'
import type { ProjectStanding } from '@/api/standing'
import { projectFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { at, came, lost, open as unsettled, reading, recently, secondsAgo, stands, stopped, task, tasks, waits, works } from '@/test/standing-fixtures'
import { startApp, until, type Answer, type TestApp } from '@/test/test-app'

const DAY = 24 * 60 * 60
const arabic: Person = { name: null, aylul_calls_me: null, language: 'ar', theme: 'system', updated_at: null }

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null; window.localStorage.clear() })

/** A project named `name`, with what the two readings say of it. */
const project = (name: string, recent: Partial<ProjectRecent> = {}, standing: Partial<ProjectStanding> = {}) => {
  const listed = { ...projectFixture, id: name.toLowerCase(), slug: name.toLowerCase(), name, created_at: new Date().toISOString() }
  return { listed, recent: came(listed, recent), standing: stands(listed, standing) }
}
type One = ReturnType<typeof project>

async function show(projects: One[], over: Record<string, Answer> = {}, person?: Person) {
  const each = Object.fromEntries(projects.flatMap(({ listed }): [string, Answer][] => [
    [`GET /api/projects/${listed.id}/threads`, []],
    [`GET /api/projects/${listed.id}/stage`, { stage: 'idea', missing: [], drift: [], map_revision: 0, blocking: [] }],
  ]))
  app = await startApp('/projects', {
    ...answers(person === undefined ? {} : { person }), 'GET /api/projects': projects.map(one => one.listed), ...each,
    'GET /api/recent': recently(projects.map(one => one.recent)), 'GET /api/standing': reading(projects.map(one => one.standing)), ...over,
  }, person)
  await until(() => names().length === projects.length)
  return app
}

const cards = () => [...document.querySelectorAll('main h2')]
const names = () => cards().map(heading => heading.textContent)
const card = (name: string) => cards().find(heading => heading.textContent === name)!.closest<HTMLElement>('[data-slot="panel"]')!
const said = (name: string) => card(name).textContent ?? ''
const linkIn = (name: string, text: string) => [...card(name).querySelectorAll('a')].find(link => link.textContent === text)?.getAttribute('href')

it('tells a finished project from one that has just begun, and says what comes next in each', async () => {
  await show([
    project('Done', { ...tasks(3, 3), last_at: secondsAgo(2 * DAY) }),
    project('Begun'),
    project('Half', { ...tasks(1, 4), last_at: secondsAgo(DAY) }),
    project('Drafted', { plans: { approved: 0, draft: 1 } }),
  ])
  await until(() => said('Begun').includes('Next (you)'))
  expect(said('Done')).toContain('All tasks are done: 3')
  expect(said('Done')).toContain('Next (you):tell the Planner what comes next')
  expect(said('Done')).toContain('Last work here: 2 days ago')
  expect(said('Begun')).toContain('No plan yet')
  expect(said('Begun')).toContain('Next (you):tell the Planner what is to be built here')
  expect(said('Begun')).toContain('No work here yet')
  expect(said('Half')).toContain('Tasks done: 1 of 4')
  expect(linkIn('Half', 'start the next task, or ask the Planner to')).toBe('/projects/half/tasks')
  expect(said('Drafted')).toContain('The plan is still a draft')
  expect(said('Drafted')).toContain('Next (you):finish the draft plan with the Planner')
})

it('says who is at it, and gives the person the first word where something waits or stopped', async () => {
  await show([
    project('Busy', tasks(1, 4, 1), { working: [works('Build the cart', { at: task(2) })] }),
    project('Asks', tasks(1, 4), { waiting: [waits('plan', 'Shop', { at: at({ workflow_id: 'w1', version: 2 }) })], working: [works('Build the cart')] }),
    project('Stopped', tasks(1, 4), { stopped: [stopped('other', 'Pay')] }),
    project('Judged', tasks(1, 4), { unsettled: [unsettled('to_judge', 'Pay')] }),
  ])
  await until(() => said('Busy').includes('Next'))
  expect(said('Busy')).toContain('Tasks done: 1 of 4 · at work: 1')
  expect(said('Busy')).toContain('Next (Executor):Build the cart')
  expect(said('Busy')).toContain('An agent is at work now')
  expect(linkIn('Asks', 'read the plan and approve it')).toBe('/projects/asks/workflows/w1')
  expect(said('Stopped')).toContain('Next (you):see why it stopped, and go on')
  expect(said('Judged')).toContain('Next (Planner):judge finished work')
})

it('puts what needs the person first, then the latest work, and holds that order while agents work', async () => {
  const table = [
    project('Old', { last_at: secondsAgo(9 * DAY) }), project('New', { last_at: secondsAgo(60) }),
    project('Stuck', { last_at: secondsAgo(8 * DAY) }, { stopped: [stopped('other', 'Pay')] }),
    project('Asks', { last_at: secondsAgo(10 * DAY) }, { waiting: [waits('question', 'Which store?')] }),
  ]
  let recent = recently(table.map(one => one.recent))
  const { queryClient } = await show(table, { 'GET /api/recent': () => Response.json(recent) })
  await until(() => names().join() === 'Asks,Stuck,New,Old')
  recent = recently(table.map(one => one.listed.id === 'old' ? { ...one.recent, last_at: secondsAgo(1) } : one.recent))
  await act(async () => { await invalidateRecent(queryClient) })
  await until(() => said('Old').includes('now'))
  expect(names()).toEqual(['Asks', 'Stuck', 'New', 'Old'])
})

it('sets the quiet projects apart, and calls none quiet that was not read', async () => {
  const quiet = { ...tasks(3, 3), last_at: secondsAgo(20 * DAY) }
  const a = await show([
    project('Quiet', quiet), project('Fresh', { last_at: secondsAgo(DAY) }), project('Waits', quiet, { waiting: [waits('question', 'Which store?')] }),
    project('Unread', { ...quiet, last_at: null, unread: [{ part: 'activity', reason: 'database is locked' }] }), project('Part', quiet, { unread: [lost('turns')] }),
  ])
  await until(() => a.button('Quiet1') !== undefined)
  act(() => a.button('Quiet1')!.click())
  expect(names()).toEqual(['Quiet'])
  act(() => a.button('Active4')!.click())
  expect(names()).not.toContain('Quiet')
  expect(names()).toHaveLength(4)
})

it.each([
  { language: 'English', person: undefined, unread: 'How far it is could not be read.', when: 'When there was last work here could not be read.', none: 'No plan yet', never: 'No work here yet', all: 'All tasks are done' },
  { language: 'Arabic', person: arabic, unread: 'تعذّرت قراءة أين وصل.', when: 'تعذّرت قراءة وقت آخر عمل هنا.', none: 'لا خطة بعد', never: 'لا عمل هنا بعد', all: 'أُنجزت كل المهام' },
])('never tells what could not be read as nothing, in $language', async t => {
  await show([project('Shop', { plans: null, tasks: null, unread: [{ part: 'plans', reason: 'x' }] })],
    { 'GET /api/recent': recently([came({ id: 'shop' }, { plans: null, tasks: null, unread: [{ part: 'plans', reason: 'x' }] })], { unread: [{ part: 'turns', reason: 'x' }] }) }, t.person)
  await until(() => said('Shop').includes(t.unread))
  expect(said('Shop')).toContain(t.when)
  for (const wrong of [t.none, t.never, t.all]) expect(said('Shop')).not.toContain(wrong)
})
