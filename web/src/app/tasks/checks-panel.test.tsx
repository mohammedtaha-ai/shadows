// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, until } from '@/test/test-app'
import type { CheckResult } from '@/api/runs'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined })

const check: CheckResult = {
  for_task: 1, id: 'build', by_shadows: false, run: ['go', 'test'], folder: null,
  reported: 'passed', reported_note: null, outcome: 'passed', matches: true, exit_code: 0,
  head_before: '123abcd89', head_after: '123abcd89', output: null, truncated: false,
  started_at: '2026-12-07T10:00:00Z', finished_at: '2026-12-07T10:01:00Z',
}

async function open(read: () => unknown) {
  const routes = answers({ attempts: [{
    id: 'a1', project_id: 'p1', workflow_id: 'w1', version: 1, task: 1, number: 1,
    thread_id: 't1', harness: 'claude-code', model: 'fake-large', state: 'committed',
  }] })
  routes['GET /api/attempts/a1/checks'] = () => Response.json(read())
  const a = (app = await startApp('/projects/p1/workflows/w1/versions/1/tasks/1', routes))
  await until(() => a.button('Report') !== undefined)
  await act(async () => a.button('Report')?.click())
  return a
}

it.each([
  [{ state: 'waiting', waiting_for: { kind: 'executor', task: 2 } }, "Waiting for T2's executor to finish"],
  [{ state: 'waiting', waiting_for: { kind: 'check', task: 3 } }, "Waiting for T3's check to finish"],
  [{ state: 'waiting', waiting_for: { kind: 'recheck', task: null } }, 'Waiting for the project recheck to finish'],
  [{ state: 'waiting', waiting_for: { kind: 'check', task: null } }, 'Waiting for a quiet project'],
  [{ state: 'waiting' }, 'Waiting for a quiet project'],
  [{ state: 'running' }, 'Shadows is running the checks'],
  [{ state: 'passed', head: '123abcd89' }, 'Passed at 123abcd'],
  [{ state: 'not_passed', head: '123abcd89' }, 'Did not pass at 123abcd'],
  [{ state: 'none' }, 'No checks'],
])('draws confirmation %j', async (confirmation, label) => {
  const a = await open(() => ({ confirmation: { head: null, waiting_for: null, ...confirmation }, checks: [] }))
  await until(() => a.text().includes(label))
})

// Core counts a contract check that could not run as passed; the page never says so above its "not run" row.
const contract = { ...check, id: 'contract', by_shadows: true, run: [], reported: null, matches: null, outcome: 'not_run' as const }
it.each([
  ['its only check did not run', [contract], 'Nothing was proved: no check ran'],
  ['one of its checks did not run', [check, contract], 'Not every check ran: 1 passed, 1 not run at 123abcd'],
])('does not call an attempt passed when %s', async (_name, checks, headline) => {
  const a = await open(() => ({ confirmation: { state: 'passed', waiting_for: null, head: '123abcd89' }, checks }))
  await until(() => a.text().includes('Confirmed: not run'))
  expect(document.querySelector('section[aria-label="Checks"] [role="status"]')?.textContent).toBe(headline)
})

it('shows the distinct and moved HEADs on their check rows', async () => {
  const a = await open(() => ({ confirmation: { state: 'not_passed', waiting_for: null, head: null }, checks: [
    check,
    { ...check, id: 'lint', outcome: 'inconclusive', head_before: 'abcdef012', head_after: 'fedcba012' },
  ] }))
  await until(() => a.text().includes('abcdef0 → fedcba0'))
  expect(a.text()).toContain('HEAD: 123abcd')
  expect(a.text()).not.toContain('Did not pass at')
})

it('follows another attempt’s progress and then its own confirmation without remounting', async () => {
  let state = 'waiting'
  let waitingFor: { kind: string; task: number } | null = { kind: 'executor', task: 2 }
  const a = await open(() => ({ confirmation: { state, waiting_for: waitingFor, head: null }, checks: [] }))
  await until(() => a.text().includes("Waiting for T2's executor"))
  const panel = a.container.querySelector('[aria-label="Checks"]')
  const project = a.sources.find(source => new URL(source.url).pathname === '/api/projects/p1/events')!
  await act(async () => project.caughtUp(0))
  const progress = (seq: number, task: number, attempt_id: string) => act(async () => {
    project.durable(seq, 'TaskProgressChanged', null, { project_id: 'p1', workflow_id: 'w1', version: 1, task, attempt_id })
  })
  waitingFor = { kind: 'check', task: 3 }
  await progress(1, 2, 'a2')
  await until(() => a.text().includes("Waiting for T3's check"))
  state = 'running'
  waitingFor = null
  await progress(2, 1, 'a1')
  await until(() => a.text().includes('Shadows is running the checks'))
  state = 'passed'
  await progress(3, 1, 'a1')
  await until(() => a.text().includes('Passed'))
  expect(a.container.querySelector('[aria-label="Checks"]')).toBe(panel)
})
