// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { answers } from '@/test/fake-daemon'
import { agentEntry, threadFixture } from '@/test/contract-fixtures'
import { startApp, until, type Answer, type TestApp } from '@/test/test-app'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined })
const candidate = { screen: { id: 'E14', revision: 1 } }
const target = { screen: { id: 'E15', revision: 2 } }
async function open(status = 'pending', scope = 1, screens: Answer = { items: [{ ...candidate, name: 'Router', eligible: true }] }) {
  const thread = { ...threadFixture, agent_role: 'ui_ux', design_origin: 'standalone', scope_revision: scope, targets: [target] }
  const entry = { ...agentEntry('s1', 'مراجعة الانتقال'), kind: 'DesignTargetSuggestion',
    card: { candidates: [candidate], status, base_scope_revision: 1, source_thread_id: 't1' } }
  const a = app = await startApp('/projects/p1/threads/t1', {
    ...answers(),
    'GET /api/projects/p1/threads': [thread],
    'GET /api/threads/t1/entries': [entry],
    'GET /api/threads/t1/queue': [],
    'GET /api/projects/p1/design-targets': screens,
    'POST /api/threads/t1/design-target-suggestions/s1/dismiss': { status: 'dismissed' },
    'PUT /api/threads/t1/design-targets': { ...thread, scope_revision: 2, targets: [target, candidate] },
  })
  await until(() => a.text().includes('مراجعة الانتقال'))
  return a
}

it('requires confirmation before adding a screen and preserves the old set', async () => {
  const a = await open()
  await until(() => a.text().includes('Router'))
  const box = document.querySelector<HTMLInputElement>('section[aria-label="Suggested screens"] input')!
  expect(a.button('Confirm selection')?.disabled).toBe(true)
  await act(async () => box.click())
  expect(a.calls).not.toContain('PUT /api/threads/t1/design-targets')
  await act(async () => a.button('Confirm selection')!.click())
  await until(() => a.text().includes('Suggestion confirmed'))
  expect(a.bodies).toContainEqual(expect.objectContaining({
    expected_scope_revision: 1, targets: [target, candidate], suggestion_entry_id: 's1',
  }))
})

it('dismisses a suggestion without a scope write', async () => {
  const a = await open()
  await until(() => a.button('Dismiss') != null)
  await act(async () => a.button('Dismiss')!.click())
  await until(() => a.text().includes('Suggestion dismissed'))
  expect(a.calls).not.toContain('PUT /api/threads/t1/design-targets')
})
it('keeps stale cards inert', async () => {
  const a = await open('pending', 2)
  expect(a.text()).toContain('Selection changed')
})
it('a screen that could not be read says so and can be read again', async () => {
  const a = await open('pending', 1, () => Response.json({ error: { code: 'INTERNAL', message: 'broken' } }, { status: 500 }))
  await until(() => a.text().includes('This screen could not be read, so it cannot be chosen yet.'))
  expect(a.text()).not.toContain('Review the current screen')
})
it('shows the durable decision on reload', async () => {
  const a = await open('confirmed', 2)
  expect(a.button('Confirm selection')).toBeUndefined()
  expect(a.text()).toContain('Suggestion confirmed')
})
