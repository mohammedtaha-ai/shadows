// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { ThreadEntry } from '@/api/threads'
import { answers, codexConfigured } from '@/test/fake-daemon'
import { agentEntry, claudeHarness, threadFixture, conversationRolesFixture } from '@/test/contract-fixtures'
import { menuItem, startApp, until, type TestApp } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null })

it('opens a Codex designer under its Claude Planner', async () => {
  const parent = '/projects/p1/threads/t1'
  const child = { ...threadFixture, id: 'd1', title: 'UI/UX design', harness: 'codex',
    agent_role: 'ui_ux', design_origin: 'linked',
    design_offer_id: 'offer', design_parent_thread_id: 't1' }
  const entry = {
    ...agentEntry('offer-entry', 'Design the login'),
    kind: 'DesignSessionOffer' as const,
    card: { offer_id: 'offer', parent_thread_id: 't1', screens: [{ id: 'E1', revision: 2 }] },
  }
  const table = answers({ harnesses: [claudeHarness, codexConfigured] })
  table['GET /api/projects/p1/conversation-roles'] = (req: Request) => {
    const linked = new URL(req.url).searchParams.get('offer_id') === 'offer'
    return Response.json({ ...conversationRolesFixture, roles: conversationRolesFixture.roles.map(role => ({
      ...role, harnesses: linked ? role.harnesses : [],
    })) })
  }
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
  expect(view.text()).toContain("Choose the designer's model and effort in its conversation")
  await until(() => view.container.querySelector('section[aria-label="UI/UX design session"] h3 svg[aria-label="UI/UX Designer"]') !== null)
  const offerArt = view.container.querySelector('section[aria-label="UI/UX design session"] h3 svg path')?.getAttribute('d')
  expect(offerArt).toBeTruthy()
  await act(async () => view.button('Start UI/UX design session')!.click())
  await until(() => view.path() === '/projects/p1/threads/d1')
  expect(view.bodies).toContainEqual(expect.objectContaining({ offer_id: 'offer', designer_harness: 'codex' }))
  await until(() => document.querySelector('li ul a[href="/projects/p1/threads/d1"]') !== null)
  await until(() => view.container.querySelector('[data-conversation-header] h1 svg[aria-label="UI/UX Designer"][width="20"]') !== null)
  expect(view.container.querySelector('[data-conversation-header] h1 svg path')?.getAttribute('d')).toBe(offerArt)
  expect(view.text()).not.toContain('Design the login')
})

it('opens the original Planner from an offer copied to a fork', async () => {
  const offer: ThreadEntry = {
    ...agentEntry('copied-offer', 'Original offer'), kind: 'DesignSessionOffer',
    card: { offer_id: 'offer', parent_thread_id: 'original', screens: [{ id: 'E1', revision: 2 }] },
  }
  const view = (app = await startApp('/projects/p1/threads/t1', answers({ entries: [offer] })))
  await until(() => view.container.querySelector('a[href="/projects/p1/threads/original"]') !== null)
  expect(view.button('Start UI/UX design session')).toBeUndefined()
})

it('opens a saved revision in the conversation dock from its card', async () => {
  const draft = {
    mockup_id: 'm1', revision: 1, screen_id: 'E1', screen_revision: 2, design_thread_id: 't1',
    entry_file: 'index.html', files: [{ path: 'index.html', media_type: 'text/html' }],
  }
  const entry: ThreadEntry = {
    ...agentEntry('saved-mockup', 'Mockup saved'), kind: 'MockupSaved',
    card: { mockup_id: draft.mockup_id, revision: draft.revision, screen_id: draft.screen_id },
  }
  const table = answers({ entries: [entry] })
  const base = '/api/projects/p1/mockups'
  const exact = `${base}/m1/revisions/1`
  table[`GET ${base}`] = { items: [{ ...draft, revision: 2 }, draft], next: null }
  table[`GET ${exact}`] = draft
  table[`GET ${exact}/preview`] = () => new Response('<p>First design</p>')
  const view = (app = await startApp('/projects/p1/threads/t1', table))
  await until(() => view.button('Open mockup v1') !== undefined)
  await act(async () => view.button('Open mockup v1')!.click())
  await until(() => view.container.querySelector('iframe[title="Mockup E1 v1"]') !== null)
  expect(view.calls).toContain(`GET ${exact}/preview`)
})

it('names the designer in an empty design conversation', async () => {
  const designer = { ...threadFixture, agent_role: 'ui_ux', design_origin: 'standalone', scope_revision: 1, targets: [] }
  const table = answers({ entries: [] })
  table['GET /api/threads/t1'] = designer
  table['GET /api/projects/p1/threads'] = [designer]
  const view = (app = await startApp('/projects/p1/threads/t1', table))
  await until(() => view.sources.some(source => source.param('thread_id') === 't1'))
  act(() => view.pushFrame('caught-up', { seq: 0 }))
  await until(() => view.text().includes('Ask the Designer about these screens.'))
  expect(view.text()).not.toContain('Ask the Planner something about this project.')
})

it('chooses the designer model before its first message', async () => {
  const designer = { ...threadFixture, agent_role: 'ui_ux', design_origin: 'standalone', scope_revision: 1, targets: [] }
  const table = answers({ entries: [] })
  table['GET /api/threads/t1'] = designer
  table['GET /api/projects/p1/threads'] = [designer]
  const view = (app = await startApp('/projects/p1/threads/t1', table))
  await until(() => view.button('fake-large') !== undefined)
  act(() => view.button('fake-large')?.click())
  await until(() => menuItem('fake-small') !== undefined)
  act(() => menuItem('fake-small')?.click())
  await until(() => view.calls.includes('PUT /api/threads/t1/session/model'))
  expect(view.calls.some(call => call.startsWith('POST /api/threads/t1/turns'))).toBe(false)
})
