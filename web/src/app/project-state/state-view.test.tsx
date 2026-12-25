// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, until } from '@/test/test-app'
import type { ProjectBoard } from '@/api/project-board'
import type { DesignElement, ElementView, PartState, PlanProgress, ProjectStateView } from '@/api/project-state'

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null })

const plan = (over: Partial<PlanProgress> = {}): PlanProgress => ({
  plan_id: 'plan1', title: 'Login plan', version: 1, workflow_id: 'w1', draft: null,
  tasks: { total: 4, done: 1, started: 2, not_started: 1 }, ...over,
})
const part = (over: Partial<PartState> = {}): PartState => ({
  part_id: 'web', title: 'Web client', kind: 'frontend', parent: null,
  elements: { planned: 1, built: 2, gap: 3, unchecked: 4 }, plans: [plan()], plans_more: 0, ...over,
})
const empty: ProjectStateView = {
  project_id: 'p1', stage: 'plans', map_revision: 5, missing: [], parts: [], parts_more: 0,
  unassigned: [], unassigned_more: 0, gaps: [], gaps_more: 0,
}
const view = (id: string, name: string, state: ElementView['state']['state'], behind = false): ElementView => {
  const element: DesignElement = {
    id, revision: 1, project_id: 'p1', part_id: 'web', outcomes: [], deleted: false, written_by: 't1',
    created_at: '2026-11-01T00:00:00Z', content: { kind: 'table', name, purpose: 'Stores rows', columns: [] },
  }
  return { element, state: { element_id: id, state, behind, built_revision: null, done: [], planned: [] } }
}
const stateOf = (over: Partial<ProjectStateView>): ProjectStateView => ({ ...empty, ...over })
const nothingInTheWay: ProjectBoard = {
  read_at: 0, unread: [], tasks_unread: 0, unread_tasks: [], worst: null, others: 0, no_longer_holds: [], no_longer_holds_more: 0,
  never_proved: [], never_proved_more: 0, outcomes: null,
}
const open = (url: string, state: (request: Request) => Response | ProjectStateView) =>
  startApp(url, { ...answers(), 'GET /api/projects/p1/board': nothingInTheWay, 'GET /api/projects/p1/state': (request: Request) => {
    const out = state(request)
    return out instanceof Response ? out : Response.json(out)
  } })
const project = (a: TestApp) => a.sources.filter(source => source.url.includes('/projects/p1/events'))

it('the_state_view_shows_stage_parts_plans_and_gaps', async () => {
  const a = app = await open('/projects/p1/state', () => stateOf({
    missing: ['roadmap'],
    parts: [part(), part({ part_id: 'api', title: 'Api', parent: 'web', plans: [], elements: { planned: 0, built: 0, gap: 0, unchecked: 0 } }),
      part({ part_id: 'db', title: '', kind: 'database', plans: [] })],
    unassigned: [plan({ plan_id: 'loose', title: 'Loose draft', workflow_id: null, draft: 'w9' })],
    gaps: [{ element_id: 'E1', kind: 'table', name: 'users', part_id: 'web', state: 'gap', why: 'no table found' }],
  }))
  await until(() => a.text().includes('Stage: plans'))
  expect(a.text()).toContain('Map revision 5')
  expect(a.text()).toContain('Missing: roadmap')
  const web = a.container.querySelector('[data-state-part="web"]')!
  expect(web.textContent).toContain('Web client')
  expect(web.textContent).toContain('1 planned · 2 built · 3 gap · 4 unchecked')
  // Whoever reads a part sees there how far each of its plans came.
  expect(web.textContent).toContain('Login plan 1 of 4 done · 2 started · 1 not started')
  expect(web.textContent).not.toContain('frontend')
  expect(web.querySelector('a[href="/projects/p1/workflows/w1"]')?.textContent).toBe('Login plan')
  const api = a.container.querySelector('[data-state-part="api"]')!
  expect(api.textContent).toContain('Nothing of this part is recorded yet.')
  expect(api.textContent).not.toContain('0 planned')
  expect(api.textContent).toContain('in Web client')
  expect(a.container.querySelector('[data-state-part="db"] a')!.textContent).toBe('database')
  const loose = a.container.querySelector('section[aria-label="Plans with no part"]')!
  expect(loose.querySelector('a[href="/projects/p1/workflows/w9"]')?.textContent).toBe('Loose draft (draft)')
  // Nothing of a draft is approved, so nothing of it is counted.
  expect(loose.textContent).not.toContain('of 4 done')
  const gaps = a.container.querySelector('section[aria-label="Gaps"]')!
  expect(gaps.textContent).toContain('E1 · table · users')
  expect(gaps.textContent).toContain('no table found')
  expect(gaps.querySelector('[data-element-state="gap"]')).not.toBeNull()
  expect(gaps.querySelector('a[href*="view=tables"]')).not.toBeNull()
})

it('remainders_are_shown_as_cores_counts', async () => {
  const a = app = await open('/projects/p1/state', () => stateOf({
    parts: [part({ plans_more: 2 })], parts_more: 3, gaps_more: 1,
    gaps: [{ element_id: 'E1', kind: 'screen', name: 'Login', part_id: 'web', state: 'unchecked', why: 'not read' }],
  }))
  await until(() => a.text().includes('Stage: plans'))
  expect(a.text()).toContain('3 more parts')
  const more = [...a.container.querySelectorAll('[data-state-part="web"] a')].find(item => item.textContent === '2 more plans')!
  expect(more.getAttribute('href')).toBe('/projects/p1/state?view=state&part=web')
  expect(a.text()).toContain('1 more gaps')
  expect(a.text()).not.toContain('No gaps.')
})

it('an_empty_project_says_the_map_comes_from_the_planner', async () => {
  const a = app = await open('/projects/p1/state', () => empty)
  await until(() => a.text().includes('No parts yet. The map comes from the Planner.'))
  // Nothing was ever compared, so nobody says that nothing is missing.
  expect(a.text()).not.toContain('No gaps.')
})

const detail = (elements: ElementView[]): ProjectStateView => stateOf({
  parts: [part()],
  part: {
    part_id: 'web', plans_more: 0, elements,
    plans: [{ plan_id: 'plan1', title: 'Login plan', version: 2, workflow_id: 'w1', counts: { total: 5, done: 1, started: 1, not_started: 3 }, tasks: [
      { number: 1, title: 'Add form', done: true, attempt: 'committed' },
      { number: 2, title: 'Wire it', done: false, attempt: 'failed' },
      { number: 3, title: 'Polish', done: false, attempt: null },
    ] }],
  },
})

it('a_part_shows_its_plans_tasks_and_elements', async () => {
  const urls: string[] = []
  const a = app = await open('/projects/p1/state?part=web', request => {
    urls.push(new URL(request.url).search)
    return detail([view('E1', 'users', 'built'), view('E2', 'sessions', 'planned', true)])
  })
  await until(() => a.container.querySelector('section[aria-label="Part detail"]') !== null)
  expect(urls[0]).toBe('?part_id=web')
  const section = a.container.querySelector('section[aria-label="Part detail"]')!
  const lines = [...section.querySelectorAll('li')].map(li => li.textContent)
  expect(lines).toContain('T1 Add formDone')
  expect(lines).toContain('T2 Wire itFailed')
  expect(lines).toContain('T3 PolishNot started')
  expect(section.textContent).toContain('1 of 5 done · 1 started · 3 not started')
  expect(section.querySelector('a[href="/projects/p1/workflows/w1/versions/2/tasks/1"]')).not.toBeNull()
  expect(section.querySelector('[data-element-state="built"]')).not.toBeNull()
  expect(section.querySelector('[data-element-state="planned"]')).not.toBeNull()
  expect(section.textContent).toContain('newer revision planned')
  expect(section.textContent).not.toContain('Show removed')
})

it('removed_elements_are_hidden_until_asked', async () => {
  const a = app = await open('/projects/p1/state?part=web', () => detail([view('E1', 'users', 'built'), view('E2', 'old', 'removed')]))
  await until(() => a.container.querySelector('section[aria-label="Part detail"]') !== null)
  const section = () => a.container.querySelector('section[aria-label="Part detail"]')!
  expect(section().textContent).toContain('users')
  expect(section().textContent).not.toContain('E2 · table · old')
  act(() => a.button('Show removed')!.click())
  await until(() => section().textContent!.includes('E2 · table · old'))
  expect(section().querySelector('[data-element-state="removed"]')).not.toBeNull()
  expect(a.button('Hide removed')).toBeDefined()
})

it('an_unknown_part_shows_cores_refusal', async () => {
  const a = app = await open('/projects/p1/state?part=nope', () =>
    Response.json({ code: 'INVALID_COMMAND', message: 'unknown part: nope' }, { status: 422 }))
  await until(() => a.text().includes('unknown part: nope'))
  expect(a.text()).toContain('INVALID_COMMAND')
  expect([...a.container.querySelectorAll('a')].some(link => link.textContent === 'All parts')).toBe(true)
})

it('an_unknown_project_shows_cores_not_found', async () => {
  const a = app = await open('/projects/p1/state', () =>
    Response.json({ code: 'INVALID_COMMAND', message: 'not found: project' }, { status: 404 }))
  await until(() => a.text().includes('not found: project'))
  expect(a.text()).toContain('INVALID_COMMAND')
})

const stateReads = (a: TestApp) => a.calls.filter(call => call === 'GET /api/projects/p1/state').length

it('task_progress_on_the_project_stream_moves_a_task_to_started_without_reload', async () => {
  let started = false
  const a = app = await open('/projects/p1/state', () => stateOf({
    parts: [part({ plans: [plan({ tasks: started ? { total: 1, done: 0, started: 1, not_started: 0 } : { total: 1, done: 0, started: 0, not_started: 1 } })] })],
  }))
  await until(() => a.text().includes('1 not started') && project(a).length > 0)
  act(() => project(a)[0].caughtUp(0))
  await until(() => stateReads(a) >= 2)
  await act(async () => { await new Promise(resolve => setTimeout(resolve, 20)) })
  const before = stateReads(a)
  started = true
  act(() => project(a)[0].durable(1, 'TaskProgressChanged', null,
    { project_id: 'p1', workflow_id: 'w1', version: 1, task: 1, attempt_id: 'a1' }))
  await until(() => a.text().includes('1 started'))
  expect(stateReads(a)).toBe(before + 1)
})

it('a_failed_refresh_keeps_the_state_and_says_it_is_an_earlier_one', async () => {
  let down = false
  const a = app = await open('/projects/p1/state', () => down
    ? Response.json({ error: { code: 'INTERNAL', message: 'broken' } }, { status: 500 }) : stateOf({ parts: [part()] }))
  await until(() => a.text().includes('Web client') && project(a).length > 0)
  down = true
  act(() => project(a)[0].caughtUp(0))
  await until(() => a.text().includes('broken'))
  expect(a.text()).toContain('Web client')
  down = false
  act(() => a.button('Retry')!.click())
  await until(() => !a.text().includes('broken'))
})

it('replayed_events_reconcile_the_state_once', async () => {
  const a = app = await open('/projects/p1/state', () => stateOf({ parts: [part()] }))
  await until(() => a.text().includes('Web client') && project(a).length > 0)
  const before = stateReads(a)
  act(() => {
    const source = project(a)[0]
    source.durable(1, 'TaskProgressChanged', null, { project_id: 'p1', workflow_id: 'w1', version: 1, task: 1, attempt_id: null })
    source.durable(2, 'CodeRecordChanged', null, { project_id: 'p1' })
    source.durable(3, 'DesignElementChanged', null, { project_id: 'p1', element_id: 'E1', revision: 1 })
  })
  await act(async () => { await new Promise(resolve => setTimeout(resolve, 20)) })
  expect(stateReads(a)).toBe(before)
  act(() => project(a)[0].caughtUp(3))
  await until(() => stateReads(a) === before + 1)
  await act(async () => { await new Promise(resolve => setTimeout(resolve, 20)) })
  expect(stateReads(a)).toBe(before + 1)
})

it('the_workspace_links_to_the_state', async () => {
  const a = app = await startApp('/projects/p1/workspace', answers())
  await until(() => [...a.container.querySelectorAll('a')].some(link => link.textContent === 'State'))
  const link = [...a.container.querySelectorAll('a')].find(item => item.textContent === 'State')!
  expect(link.getAttribute('href')!.endsWith('/projects/p1/state?view=state')).toBe(true)
})

it('says how far each plan came under every part it touches, and under its outcomes only what serves them', async () => {
  const outcome = (id: string, title: string, plans: string[], total: number) =>
    ({ outcome_id: id, title, plans, tasks: { total, done: 1, started: 2, not_started: total - 3 } })
  const pay = plan({ plan_id: 'plan2', title: 'Pay plan', workflow_id: 'w2', tasks: { total: 3, done: 0, started: 0, not_started: 3 } })
  const a = app = await open('/projects/p1/state', () => stateOf({
    parts: [part({ plans: [plan(), pay] }), part({ part_id: 'api', title: 'Api' })],
    unassigned: [plan({ plan_id: 'plan3', title: 'Tidy plan', workflow_id: 'w3', tasks: { total: 2, done: 2, started: 0, not_started: 0 } })],
    unassigned_more: 5, task_totals: { total: 9, done: 3, started: 2, not_started: 4 },
    outcomes: [outcome('o1', 'Sign in', ['plan1'], 4), outcome('o2', 'Pay', ['plan1', 'plan2', 'cut'], 7)], outcomes_more: 4,
  }))
  await until(() => a.text().includes('Sign in'))
  const line = (title: string) => [...a.container.querySelectorAll('section[aria-label="Outcomes"] > ul > li')].find(li => li.textContent!.startsWith(title))!
  expect(line('Sign in').textContent).toBe('Sign in 1 of 4 tasks doneServed by Login plan')
  expect(line('Pay').textContent).toBe('Pay 1 of 7 tasks doneServed by Login plan, Pay plan1 more plans')
  expect(line('Pay').querySelector('a')!.getAttribute('href')).toBe('/projects/p1/workspace?view=roadmap&outcome=o2')
  expect(a.text()).toContain('4 more outcomes')
  const under = (id: string) => a.container.querySelector(`[data-state-part="${id}"]`)!.textContent
  expect(under('web')).toContain('Login plan 1 of 4 done · 2 started · 1 not started')
  expect(under('web')).toContain('Pay plan 0 of 3 done')
  expect(under('api')).toContain('Login plan 1 of 4 done · 2 started · 1 not started')
  const loose = a.container.querySelector('section[aria-label="Plans with no part"]')!
  expect(loose.textContent).toContain('Tidy plan 2 of 2 done')
  // Those left out are on the page that has every plan with its progress.
  expect([...loose.querySelectorAll('a')].find(item => item.textContent === '5 more plans')!.getAttribute('href')).toBe('/projects/p1/tasks')
  expect(a.container.querySelector('section[aria-label="Task totals"]')!.textContent).toContain('3 of 9 done · 2 started · 4 not started')
})

it('a_selected_part_in_state_shows_each_tasks_access', async () => {
  const a = app = await open('/projects/p1/state?part=web', () => stateOf({
    parts: [part()],
    part: { part_id: 'web', plans_more: 0, elements: [], plans: [{ plan_id: 'plan1', title: 'Login plan', version: 2, workflow_id: 'w1',
      counts: { total: 1, done: 0, started: 1, not_started: 0 }, tasks: [{ number: 1, title: 'Add form', done: false, attempt: 'running', access: 'read_write' }] }] },
  }))
  await until(() => a.text().includes('Add form'))
  expect(a.text()).toContain('Reads and writes')
})
