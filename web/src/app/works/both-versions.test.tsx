// @vitest-environment happy-dom

import { afterEach, expect, it } from 'vitest'
import { startApp, type TestApp, until } from '@/test/test-app'
import { attemptOfWork, workAnswers, workFixture } from '@/test/work-fixtures'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined; localStorage.clear() })

const brought = (over: Record<string, unknown> = {}) => ({
  own: 'e'.repeat(40), theirs: 'f'.repeat(40), commit: 'd'.repeat(40), both: ['shop/orders.ts'], taken: ['shop/logo.png'], settled: false, ...over,
})
const inWork = (over: Record<string, unknown> = {}) => workFixture({ state: 'open', result: null, result_tree: null, brought_in: brought(), ...over } as never)
const note = () => document.querySelector('[data-both-versions]')
const run = (latest: unknown) => ({
  latest, done: false, done_reason: null, done_by: null, stands_over: null, no_longer_holds: false, needs: [], author_waiting: false,
  executor: null, confirmation: null, closing: null, start: { allowed: false, code: 'in_review', reason: null, clash: [] },
})
const open = async (work: ReturnType<typeof inWork>, attempts: Record<string, unknown>[] = [attemptOfWork({ state: 'running', commit: null })]) => {
  const view = app = await startApp('/projects/p1/works/k1', {
    ...workAnswers({ work }), 'GET /api/workflows/w1/versions/1/tasks/1/attempts': attempts, 'GET /api/workflows/w1/versions/1/tasks/1': run(attempts[0]),
  })
  await until(() => view.button('Reject') !== undefined || view.button('Accept') !== undefined)
  return view
}

it('names to the person who took over the files they have to choose in, and the ones taken as theirs', async () => {
  await open(inWork({ taken_over_at: '2026-12-24T12:00:00Z' }))
  await until(() => note() !== null)
  expect(note()!.textContent).toContain('Choose what stays')
  expect(note()!.textContent).toContain('orders.ts')
  expect(note()!.textContent).toContain('logo.png')
  expect(note()!.textContent).toContain('eeeeeee')
})

it('leaves the choice to the agent while the work is the agent’s', async () => {
  await open(inWork())
  await until(() => note() !== null)
  expect(note()!.textContent).toContain('wait for its agent')
  expect(note()!.textContent).not.toContain('Choose what stays')
})

it('offers no way in for the result from before while both versions are still in the files', async () => {
  const view = await open(inWork(), [attemptOfWork({ id: 'a2', number: 2, state: 'failed', commit: null, addition: 'Bring the two together' }), attemptOfWork()])
  await until(() => note() !== null && view.button('Send it again') !== undefined)
  expect(view.button('Done, and take it into my folder')).toBeUndefined()
  expect(view.text()).toContain('before it chose')
  expect(view.text()).not.toContain('Being worked on')
  expect(view.button('Take over')).toBeDefined()
  expect(document.querySelector('section[aria-label="Proven"]')).toBeNull()
})

it('does not point at accepting while the same lines stand against each other', async () => {
  const view = await open(workFixture({ reason: { kind: 'conflict', files: ['shop/orders.ts'] } } as never), [attemptOfWork()])
  await until(() => document.querySelector('section[aria-label="Proven"]') !== null)
  expect(view.button('Accept')!.className).toBe(view.button('Send back')!.className)
})

it('says nothing more of the two versions once they were settled, but still which files were taken as the person’s', async () => {
  await open(workFixture({ brought_in: brought({ settled: true }) } as never), [attemptOfWork()])
  await until(() => note() !== null)
  expect(note()!.textContent).not.toContain('orders.ts')
  expect(note()!.textContent).toContain('logo.png')
})
