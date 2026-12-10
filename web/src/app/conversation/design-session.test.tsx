// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { answers, codexConfigured } from '@/test/fake-daemon'
import { agentEntry, claudeHarness, threadFixture } from '@/test/contract-fixtures'
import { startApp, until, type TestApp } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null })

it('opens a Codex designer under its Claude Planner', async () => {
  const parent = '/projects/p1/threads/t1'
  const child = { ...threadFixture, id: 'd1', title: 'UI/UX design', harness: 'codex',
    design_offer_id: 'offer', design_parent_thread_id: 't1' }
  const entry = {
    ...agentEntry('offer-entry', 'Design the login'),
    kind: 'DesignSessionOffer' as const,
    card: { offer_id: 'offer', parent_thread_id: 't1', screens: [{ id: 'E1', revision: 2 }] },
  }
  const table = answers({ harnesses: [claudeHarness, codexConfigured] })
  table['GET /api/threads/t1/entries'] = [entry]
  table['GET /api/projects/p1/agent-setup'] = { status: 'skipped', path: '.claude/agents/ui-ux.md' }
  table['GET /api/threads/d1'] = child
  table['GET /api/threads/d1/entries'] = []
  table['GET /api/threads/d1/operations'] = []
  table['POST /api/projects/p1/threads/t1/design-sessions'] = () => {
    table['GET /api/projects/p1/threads'] = [threadFixture, child]
    return Response.json(child)
  }
  const view = (app = await startApp(parent, table))
  await until(() => view.button('Start UI/UX design session')?.disabled === false)
  await act(async () => view.button('Start UI/UX design session')!.click())
  await until(() => view.path() === '/projects/p1/threads/d1')
  expect(view.bodies).toContainEqual(expect.objectContaining({ offer_id: 'offer', designer_harness: 'codex' }))
  await until(() => document.querySelector('li ul a[href="/projects/p1/threads/d1"]') !== null)
  expect(view.text()).not.toContain('Design the login')
})
