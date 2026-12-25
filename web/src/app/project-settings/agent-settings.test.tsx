// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { RoleCatalog } from '@/api/conversation-roles'
import { heldProject } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { startApp, typeInto, until, type TestApp } from '@/test/test-app'

const page = '/projects/p1/settings'
const designerUrl = '/api/projects/p1/codex-designer-instructions'
let app: TestApp | null = null

afterEach(() => {
  app?.unmount()
  app = null
})

/** A project whose person holds its agents to a list, which is when the list shows. */
const held = () => {
  const table = answers()
  table['GET /api/projects'] = [heldProject]
  return table
}
const field = (label: string) => document.querySelector<HTMLTextAreaElement>(`textarea[aria-label="${label}"]`)
const choose = (view: TestApp, name: string) => act(() => view.button(name)!.click())

it('keeps_each_instruction_draft_in_its_scope', async () => {
  const table = answers({ instructions: { body: 'Saved plan', number: 1, created_at: '2026-12-10' } })
  table[`GET ${designerUrl}`] = { base_prompt: 'Built-in', starter_skills: [], project: { body: 'Saved design', number: 1, created_at: '2026-12-10' } }
  table['GET /api/projects/p1/codex-designer-extensions'] = { skills: [], mcp: [], unsupported: [] }
  table['GET /api/projects/p2/planner-instructions'] = { body: 'Other project plan', number: 1, created_at: '2026-12-10' }
  table['GET /api/projects/p2/codex-designer-instructions'] = { base_prompt: 'Built-in', starter_skills: [], project: null }
  table['GET /api/projects/p2/codex-designer-extensions'] = { skills: [], mcp: [], unsupported: [] }
  table['GET /api/projects/p2/conversation-roles'] = table['GET /api/projects/p1/conversation-roles']
  const view = (app = await startApp(page, table))
  await until(() => field('Planner instructions')?.value === 'Saved plan')
  typeInto(field('Planner instructions')!, 'راجع الشاشات قبل التخطيط')

  choose(view, 'UI/UX Designer')
  await until(() => field('Codex designer instructions')?.value === 'Saved design')
  typeInto(field('Codex designer instructions')!, 'Draft for design')
  choose(view, 'Claude Code')
  await until(() => view.button('Claude Code')!.getAttribute('aria-pressed') === 'true')
  choose(view, 'Codex')
  await until(() => field('Codex designer instructions')?.value === 'Draft for design')

  await act(() => view.queryClient.invalidateQueries())
  choose(view, 'Planner')
  await until(() => field('Planner instructions') !== null)
  const planner = field('Planner instructions')!
  choose(view, 'Codex')
  await until(() => view.button('Codex')!.getAttribute('aria-pressed') === 'true')
  expect(field('Planner instructions')?.value).toBe('راجع الشاشات قبل التخطيط')
  choose(view, 'UI/UX Designer')
  await until(() => field('Codex designer instructions') !== null)
  const designer = field('Codex designer instructions')!
  expect(designer.value).toBe('Draft for design')
  expect(designer.value).not.toBe(planner.value)

  act(() => { window.history.pushState(null, '', '/projects/p2/settings'); window.dispatchEvent(new PopStateEvent('popstate')) })
  await until(() => field('Planner instructions')?.value === 'Other project plan')
  expect(field('Planner instructions')!.value).not.toBe(planner.value)
  choose(view, 'UI/UX Designer')
  await until(() => field('Codex designer instructions') !== null)
  expect(field('Codex designer instructions')!.value).toBe('')
})

it('says that what each agent can run in could not be read, and reads it again when asked', async () => {
  let lost = true
  const table = answers()
  const roles = table['GET /api/projects/p1/conversation-roles']
  table['GET /api/projects/p1/conversation-roles'] = () => lost
    ? Response.json({ error: { code: 'INTERNAL', message: 'broken' } }, { status: 500 }) : Response.json(roles)
  const view = (app = await startApp(page, table))
  await until(() => view.text().includes('could not be read'))
  // Nothing was learnt of the agent, so it is not told as one the project does not have.
  expect(view.text()).not.toContain('does not list this agent')
  lost = false
  choose(view, 'Retry')
  await until(() => !view.text().includes('could not be read'))
})

it('says a reason several access rows share once, and keeps a different one on its row', async () => {
  const shared = 'Isolated access for this role has not been verified.'
  const own = 'Needs a newer CLI.'
  const rule = (key: string, reason: string) => ({
    role: 'planner', scope: 'blocked', enabled: false, applies: 'next_open', effective: 'excluded', reason,
    item: { key, name: `Item ${key}`, kind: 'plugin', marketplace: 'market', revision: 'r1', scope: 'user',
      availability: 'ready', installed: true, description: '' },
  })
  const table = held()
  table['GET /api/projects/p1/native-access/claude-code'] = { project_id: 'p1', profile_id: 'profile-a', cli: 'claude-code',
    revision: 1, complete: true, saved: [], rules: [rule('a', shared), rule('b', shared), rule('c', own)] }
  const view = (app = await startApp(page, table))
  await until(() => view.button('Item c') !== undefined)

  const count = (text: string) => view.text().split(text).length - 1
  expect(count(shared)).toBe(1)
  expect(count(own)).toBe(1)
  expect(view.button('Item a')).toBeDefined()
  expect(view.button('Item b')).toBeDefined()
  expect(view.button('Item c')!.textContent).toContain(own)
})

it('moves between agents and sections with the keyboard-reachable buttons', async () => {
  const view = (app = await startApp(page, answers()))
  await until(() => view.button('Planner') !== undefined)
  expect(view.button('Planner')!.getAttribute('aria-pressed')).toBe('true')
  choose(view, 'Allowed modes')
  await until(() => view.button('Allowed modes')!.getAttribute('aria-current') === 'page')
  await until(() => view.text().includes('Claude Code'))
})

it('grants the plugin, toggles a child and removes a missing grant by saved identity', async () => {
  const table = held()
  const path = '/api/projects/p1/native-access/claude-code'
  const rule = (key: string, enabled: boolean, parent_key?: string) => ({
    role: 'planner', scope: 'agent', enabled, applies: 'next_open',
    item: { key, kind: key === 'Kit' ? 'plugin' : 'skill', name: key, parent_key, description: key + ' instructions',
      marketplace: 'Source', revision: 'r1', installed: true },
  })
  const access = (revision: number) => ({
    project_id: 'p1', profile_id: 'profile-a', cli: 'claude-code', revision, complete: true,
    rules: [rule('Other', false), rule('Kit', revision > 0), rule('Layout', revision === 1, 'Kit')],
    saved: [{item_key:'lost',item_revision:'old',role:'planner',skills_off:[]},
      ...(revision ? [{item_key:'Kit',item_revision:'r1',role:'planner',skills_off:revision === 2 ? ['Layout'] : []}] : [])],
  })
  let revision = 0
  table['GET ' + path] = access(0)
  table['PUT ' + path] = () => {
    table['GET ' + path] = access(++revision)
    return Response.json({project_id:'p1',profile_id:'profile-a',cli:'claude-code',revision})
  }
  const view = (app = await startApp(page, table))
  await until(() => !!view.button('Kit'))
  expect(view.text().indexOf('Kit')).toBeLessThan(view.text().indexOf('Other instructions'))
  const toggle = (name:string) => document.querySelector<HTMLInputElement>(`input[role="switch"][aria-label="${name}"]`)
  act(() => toggle('Kit')!.click())
  await until(() => view.text().includes('1 of 1 skills'))
  expect(view.bodies[0]).toMatchObject({changes:[{item_key:'Kit',enabled:true}]})
  choose(view,'Kit')
  await until(() => !!toggle('Layout') && !toggle('Layout')!.disabled)
  act(() => toggle('Layout')!.click())
  await until(() => view.text().includes('0 of 1 skills'))
  expect(view.bodies[1]).toMatchObject({changes:[{item_key:'Layout',enabled:false}]})
  choose(view,'Back to access')
  await until(() => !!view.button('Remove') && !view.button('Remove')!.disabled)
  choose(view,'Remove')
  await until(() => view.bodies.length === 3)
  expect(view.bodies[2]).toMatchObject({changes:[{item_key:'lost',item_revision:'old',enabled:false}]})
})

it('keeps the CLIs choosable while the designer cannot start', async () => {
  const table = answers()
  const catalog = table['GET /api/projects/p1/conversation-roles'] as RoleCatalog
  table['GET /api/projects/p1/conversation-roles'] = {
    ...catalog,
    roles: catalog.roles.map(r => r.id !== 'ui_ux' ? r : {
      ...r,
      harnesses: r.harnesses.map(h => ({ ...h, available: false, reason: 'This CLI is not installed' })),
    }),
  }
  table[`GET ${designerUrl}`] = { base_prompt: 'Built-in', starter_skills: [], project: null }
  table['GET /api/projects/p1/codex-designer-extensions'] = { skills: [], mcp: [], unsupported: [] }
  const view = (app = await startApp(page, table))
  await until(() => view.button('UI/UX Designer') !== undefined)

  choose(view, 'UI/UX Designer')
  await until(() => view.button('Codex')?.getAttribute('aria-pressed') === 'true')
  expect(view.button('Claude Code')!.disabled).toBe(false)
  expect(view.button('Claude Code')!.title).toBe('This CLI is not installed')

  choose(view, 'Claude Code')
  await until(() => view.button('Claude Code')!.getAttribute('aria-pressed') === 'true')
})
