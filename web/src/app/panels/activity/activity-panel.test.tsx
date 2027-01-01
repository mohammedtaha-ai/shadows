// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { planFixture, planListing, toolCardEntry, toolCardFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { startApp, type TestApp, until } from '@/test/test-app'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined; localStorage.clear() })

async function openActivity(routes: ReturnType<typeof answers>) {
  const view = (app = await startApp('/projects/p1/threads/t1', routes))
  await until(() => view.button('Side panel') !== undefined)
  await act(async () => view.button('Side panel')!.click())
  return view
}

const click = (button: HTMLElement | undefined) => act(async () => button!.click())

it('lists a running executor and stops it once the person confirms', async () => {
  const routes = answers()
  routes['GET /api/projects/p1/executions'] = [{
    id: 'a1', workflow_id: 'w1', version: 1, task: 2, number: 1, thread_id: 'executor-a1',
    state: 'running', harness: 'claude-code', model: 'fake-large', effort: null,
    started_at: '2026-12-10T00:00:00Z', ended_at: null, plan_title: 'Plan', task_title: 'Router checks',
  }]
  routes['POST /api/attempts/a1/stop'] = () => Response.json({})
  const view = await openActivity(routes)
  await until(() => view.button('Stop') !== undefined)
  await click(view.button('Stop'))
  await until(() => document.querySelector('[role="dialog"]') !== null)
  await click(view.buttons('Stop').at(-1))
  await until(() => view.calls.includes('POST /api/attempts/a1/stop'))
})

it('shows a file this conversation edited as an output and opens its changes', async () => {
  const routes = answers()
  routes['GET /api/threads/t1/entries'] = [toolCardEntry('edit', 'Edit', toolCardFixture({
    tool: 'Edit', kind: 'edit', target: 'notes.md',
    diff: [{ path: '/work/notes.md', old_start: 1, new_start: 1, lines: [{ op: 'add', text: 'new line' }] }],
  }))]
  const view = await openActivity(routes)
  const output = () => document.querySelector<HTMLButtonElement>('section[aria-label="Outputs"] button[title="/work/notes.md"]')
  await until(() => output() !== null)
  await click(output()!)
  await until(() => view.container.querySelector('[role="tab"][aria-selected="true"]')?.textContent?.trim() === 'Changes')
})

it('shows one recheck of two plans as one row that names both', async () => {
  const plans = ['w1', 'w2'].map((id, at) => planListing(planFixture({ id, plan_id: `plan${at + 1}`, title: `Plan ${at + 1}` })))
  const routes = answers({ plans })
  for (const id of ['w1', 'w2']) routes[`GET /api/workflows/${id}/recheck`] = {
    recheck_id: 'r1', created_at: '2026-12-01T10:00:00Z', finished_at: null, counts: { passed: 1, failed: 0, unfinished: 5 },
  }
  const view = await openActivity(routes)
  await until(() => view.text().includes('Plan 1 and Plan 2'))
  expect(view.text().split('Rechecking done tasks')).toHaveLength(2)
})
