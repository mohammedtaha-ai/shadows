// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { startApp, type TestApp, until } from '@/test/test-app'
import { workAnswers, workFixture } from '@/test/work-fixtures'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined })

const rows = () => [...document.querySelectorAll<HTMLAnchorElement>('main a[href^="/projects/p1/works/"]')]

it('finds a finished work without its conversation: what waits stands first and opens its review', async () => {
  app = await startApp('/projects/p1/works', { ...workAnswers(), 'GET /api/projects/p1/works': [
    workFixture({ id: 'k1', number: 1, state: 'applied', applied_commit: 'c' }),
    workFixture({ id: 'k2', number: 2, state: 'open', result: null }),
    workFixture({ id: 'k3', number: 3, reason: { kind: 'checks_not_passed', checks: ['T1/c1'], not_run: [], proved_nothing: [] } }),
    workFixture({ id: 'k4', number: 4, state: 'deleted' }),
  ] })
  await until(() => rows().length > 0)
  expect(rows().map(row => row.getAttribute('href'))).toEqual(['/projects/p1/works/k3', '/projects/p1/works/k2', '/projects/p1/works/k1'])
  expect(rows()[0]!.textContent).toContain('a check did not pass')
  act(() => app!.button('Show them (1)')!.click())
  expect(rows()).toHaveLength(4)
})

it('puts a finished attempt nobody judged under what waits for the person, although its work is still open', async () => {
  const place = { thread_id: null, group_id: null, workflow_id: 'w1', version: 1, task: 1, attempt_id: 'a1', work_id: 'k1', request_id: null, item_id: null }
  const result = { kind: 'result', title: 'Save the order', agent: null, since: 1, blocks_agent: false, held: null, at: place }
  app = await startApp('/projects/p1/works', { ...workAnswers(),
    'GET /api/projects/p1/works': [workFixture({ state: 'open' }), workFixture({ id: 'k2', number: 2, state: 'open' })],
    'GET /api/standing': { read_at: 1, unread: [], projects: [
      { project_id: 'p1', title: 'Shop', assistant: false, waiting: [result], working: [], stopped: [], older_stopped: 0, unsettled: [], unread: [] },
    ] } })
  await until(() => document.querySelectorAll('section[aria-label="Waits for you"] li').length === 1)
  expect(document.querySelectorAll('section[aria-label="Being worked on"] li').length).toBe(1)
})

it('says that an agent stopped, never that its work is being worked on', async () => {
  const place = { thread_id: null, group_id: null, workflow_id: 'w1', version: 1, task: 1, attempt_id: 'a1', work_id: null, request_id: null, item_id: null }
  const stopped = { agent: 'codex', title: 'Save the order', cause: 'no_commit', how: 'failed', reason: null, resets_at: null, ended_at: 1, at: place }
  app = await startApp('/projects/p1/works', { ...workAnswers(),
    'GET /api/projects/p1/works': [
      workFixture({ state: 'open' }), workFixture({ id: 'k2', number: 2, state: 'open', owner: { kind: 'task', workflow_id: 'w1', version: 1, task: 2 } }),
      workFixture({ id: 'k3', number: 3, state: 'rejected' }),
    ],
    'GET /api/standing': { read_at: 1, unread: [], projects: [
      { project_id: 'p1', title: 'Shop', assistant: false, waiting: [], working: [], stopped: [stopped], older_stopped: 0, unsettled: [], unread: [] },
    ] } })
  await until(() => document.querySelectorAll('section[aria-label="Waits for you"] li').length === 1)
  expect(document.querySelector('section[aria-label="Waits for you"]')!.textContent).toContain('Its agent stopped')
  expect(document.querySelectorAll('section[aria-label="Being worked on"] li').length).toBe(1)
})

it('never says a work is waiting for the person while its checks run, nor that one let in over them is in order', async () => {
  app = await startApp('/projects/p1/works', { ...workAnswers(), 'GET /api/projects/p1/works': [
    workFixture({ id: 'k1', number: 1, reason: { kind: 'checking' } }),
    workFixture({ id: 'k2', number: 2, state: 'applied', applied_commit: 'c', accepted_over: { checks: ['c2'], reason: 'It is urgent', at: '2026-12-24T12:05:00Z' } }),
    // From a newer Core than this page.
    workFixture({ id: 'k3', number: 3, reason: { kind: 'another' } as never }), workFixture({ id: 'k4', number: 4, state: 'elsewhere' as never }),
  ] })
  await until(() => rows().length === 4)
  const under = (title: string) => document.querySelector(`section[aria-label="${title}"]`)?.textContent ?? ''
  expect(under('Being worked on')).toContain('Its checks are running')
  expect(under('In your files')).toContain('despite its checks')
})

it('says there is nothing yet, and never over a list that could not be read', async () => {
  const none = 'No agent has worked in files of its own here yet.'
  app = await startApp('/projects/p1/works', { ...workAnswers(), 'GET /api/projects/p1/works': [] })
  await until(() => app!.text().includes(none))
  app.unmount()
  app = await startApp('/projects/p1/works', { ...workAnswers(), 'GET /api/projects/p1/works': () => new Response('', { status: 500 }) })
  await until(() => app!.button('Retry') !== undefined)
  expect(app.text()).not.toContain(none)
})
