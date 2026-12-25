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
    workFixture({ id: 'k3', number: 3, reason: { kind: 'checks_not_passed', checks: ['T1/c1'] } }),
    workFixture({ id: 'k4', number: 4, state: 'deleted' }),
  ] })
  await until(() => rows().length > 0)
  expect(rows().map(row => row.getAttribute('href'))).toEqual(['/projects/p1/works/k3', '/projects/p1/works/k2', '/projects/p1/works/k1'])
  expect(rows()[0]!.textContent).toContain('a check did not pass')
  act(() => app!.button('Show them (1)')!.click())
  expect(rows()).toHaveLength(4)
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
