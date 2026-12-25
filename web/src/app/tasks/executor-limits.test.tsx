// @vitest-environment happy-dom
//
// What a person reads about the executor before they start it.

import { afterEach, expect, it } from 'vitest'
import type { Attempt, TaskRun } from '@/api/runs'
import { planFixture, planTask } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, until } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => {
  app?.unmount()
  app = null
})

const ASKS = 'does not ask you while it works'
const run = (extra: Partial<TaskRun> = {}): TaskRun => ({
  task: 1, author_waiting: false, confirmation: null, done: false, done_at: null, done_by: null,
  done_reason: null, latest: null, needs: [], start: { clash: [], allowed: true, code: null, reason: null },
  executor: { harness: 'claude-code', model: 'fake-large', effort: 'high', chosen_at: 'now', chosen_by: 'planner' }, ...extra,
} as TaskRun)

async function open(taskRun: TaskRun, writes: string[]) {
  app = await startApp('/projects/p1/workflows/w1/versions/1/tasks/1', answers({
    taskRun, plan: planFixture({ tasks: [planTask(1, 'First', { writes })] }),
  }))
  await until(() => app?.button('Mark done') !== undefined || app?.button('Mark not done') !== undefined)
  return app
}

it('says beside Start that the executor does not ask, and what it may write', async () => {
  const a = await open(run(), ['src/a.ts', 'src/b.ts', 'src/c.ts', 'src/d.ts', 'src/e.ts'])
  expect(a.button('Start')).toBeDefined()
  const said = [...a.container.querySelectorAll('header p')].find(line => line.textContent?.includes(ASKS))!
  expect([...said.querySelectorAll('bdi[dir="ltr"]')].map(path => path.textContent)).toEqual(['src/a.ts', 'src/b.ts', 'src/c.ts'])
  expect(said.textContent).toContain('2 more')
  expect(said.textContent).toContain('the Planner decides')
})

it('says it as well where the start waits on saved files, which can be left aside', async () => {
  const a = await open(run({ start: { clash: [{ path: 'src/a.ts', why: 'changed' }], allowed: false, code: 'saved_clash', reason: 'saved files clash' } as TaskRun['start'] }), ['src/a.ts'])
  expect(a.button('Start without them')).toBeDefined()
  expect(a.text()).toContain(ASKS)
})

it.each([
  ['a task that runs', { latest: { id: 'a1', state: 'running', number: 1, thread_id: 't1', operation_id: null } as Attempt }],
  ['a task marked done', { done: true, done_at: 'now' }],
  ['a task that cannot start yet', { start: { clash: [], allowed: false, code: 'needs_not_done', reason: 'T2 is not done' } as TaskRun['start'] }],
])('leaves it out for %s', async (_name, extra) => {
  const a = await open(run(extra), ['src/a.ts'])
  expect(a.text()).not.toContain(ASKS)
})
