// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { RoleCatalog } from '@/api/conversation-roles'
import { answers } from '@/test/fake-daemon'
import { startApp, typeInto, until, type TestApp } from '@/test/test-app'

const page = '/projects/p1/settings'
const designerUrl = '/api/projects/p1/codex-designer-instructions'
const setupUrl = '/api/projects/p1/agent-setup'
let app: TestApp | null = null

afterEach(() => {
  app?.unmount()
  app = null
})

const field = (label: string) => document.querySelector<HTMLTextAreaElement>(`textarea[aria-label="${label}"]`)
const choose = (view: TestApp, name: string) => act(() => view.button(name)!.click())

it('keeps_each_instruction_draft_in_its_scope', async () => {
  const table = answers({ instructions: { body: 'Saved plan', number: 1, created_at: '2026-12-10' } })
  table[`GET ${designerUrl}`] = { base_prompt: 'Built-in', starter_skills: [], project: { body: 'Saved design', number: 1, created_at: '2026-12-10' } }
  table['GET /api/projects/p1/codex-designer-extensions'] = { skills: [], mcp: [], unsupported: [] }
  table[`GET ${setupUrl}`] = { status: 'pending', path: '.claude/agents/ui-ux.md' }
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
  await until(() => view.button('Install agent') !== undefined)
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

it('keeps the setup link on the Claude designer consent flow', async () => {
  const table = answers()
  table[`GET ${setupUrl}`] = { status: 'pending', path: '.claude/agents/ui-ux.md' }
  const view = (app = await startApp(`${page}?setup=ui-ux`, table))
  await until(() => view.button('Install agent') !== undefined)
  expect(view.button('Skip')).toBeDefined()
})

it('keeps the CLIs choosable and offers the Claude setup while the designer cannot start', async () => {
  const table = answers()
  const catalog = table['GET /api/projects/p1/conversation-roles'] as RoleCatalog
  table['GET /api/projects/p1/conversation-roles'] = {
    ...catalog,
    roles: catalog.roles.map(r => r.id !== 'ui_ux' ? r : {
      ...r,
      harnesses: r.harnesses.map(h => ({ ...h, available: false, reason: 'Install the Claude UI/UX agent in Project settings' })),
    }),
  }
  table[`GET ${designerUrl}`] = { base_prompt: 'Built-in', starter_skills: [], project: null }
  table['GET /api/projects/p1/codex-designer-extensions'] = { skills: [], mcp: [], unsupported: [] }
  table[`GET ${setupUrl}`] = { status: 'pending', path: '.claude/agents/ui-ux.md' }
  const view = (app = await startApp(page, table))
  await until(() => view.button('UI/UX Designer') !== undefined)

  choose(view, 'UI/UX Designer')
  await until(() => view.button('Install agent') !== undefined)
  expect(view.button('Codex')!.getAttribute('aria-pressed')).toBe('true')
  expect(view.button('Claude Code')!.disabled).toBe(false)
  expect(view.button('Claude Code')!.title).toBe('Install the Claude UI/UX agent in Project settings')

  choose(view, 'Claude Code')
  await until(() => view.button('Claude Code')!.getAttribute('aria-pressed') === 'true')
  expect(view.button('Install agent')).toBeDefined()
})

it('says a reason several access rows share once, and keeps a different one on its row', async () => {
  const shared = 'Isolated access for this role has not been verified.'
  const own = 'Needs a newer CLI.'
  const rule = (key: string, reason: string) => ({
    role: 'planner', scope: 'blocked', enabled: false, applies: 'next_open', effective: 'excluded', reason,
    item: { key, name: `Item ${key}`, kind: 'plugin', marketplace: 'market', revision: 'r1', scope: 'user',
      availability: 'ready', installed: true, description: '' },
  })
  const table = answers()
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
