// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { answers } from '@/test/fake-daemon'
import { startApp, typeInto, until, type TestApp } from '@/test/test-app'

const api = '/api/projects/p1/agent-setup'
const page = '/projects/p1/settings'
const designer = `${page}?agent_role=ui_ux&cli=claude-code`
const path = '.claude/agents/ui-ux.md'
let app: TestApp | null = null

afterEach(() => {
  app?.unmount()
  app = null
})

it('declining setup keeps the project open and allows later install', async () => {
  const table = answers()
  table[`GET ${api}`] = { status: 'pending', path }
  table[`PUT ${api}`] = () => {
    const saved = { status: 'skipped', path }
    table[`GET ${api}`] = saved
    return Response.json(saved)
  }
  const view = (app = await startApp(`${page}?setup=ui-ux`, table))
  await until(() => view.button('Skip') !== undefined)
  expect(view.calls).not.toContain(`PUT ${api}`)
  act(() => view.button('Skip')!.click())
  await until(() => view.calls.includes(`PUT ${api}`))
  expect(view.bodies.at(-1)).toMatchObject({ action: 'skip', command_id: expect.any(String) })

  await until(() => view.path() === '/projects/p1/new')
  table[`PUT ${api}`] = () => {
    const saved = { status: 'installed', path }
    table[`GET ${api}`] = saved
    return Response.json(saved)
  }
  const settings = () => document.querySelector<HTMLAnchorElement>(`a[href="${page}"]`)
  await until(() => settings() !== null)
  await act(async () => settings()!.click())
  act(() => { window.history.pushState(null, '', designer); window.dispatchEvent(new PopStateEvent('popstate')) })
  await until(() => view.button('Install agent')?.disabled === false)
  expect(view.text()).toContain('Setup skipped')
  expect(view.calls.filter(call => call === `PUT ${api}`)).toHaveLength(1)
  await act(async () => view.button('Install agent')!.click())
  await until(() => view.calls.filter(call => call === `PUT ${api}`).length === 2)
  await until(() => view.text().includes('Claude designer agent installed'))
  expect(view.text()).not.toContain('Install the project agent')
  expect(view.text()).toContain('Claude designs with this project')
  expect(view.bodies.at(-1)).toMatchObject({ action: 'install', command_id: expect.any(String) })
})

it('an agent file conflict explains the existing file', async () => {
  const table = answers()
  table[`GET ${api}`] = { status: 'conflict', path }
  const view = (app = await startApp(designer, table))
  await until(() => view.text().includes('Shadows could not use the existing agent path'))
  expect(view.text()).toContain(path)
  expect(view.calls).not.toContain(`PUT ${api}`)
})

it('an earlier shipped designer offers an update that can wait', async () => {
  const table = answers()
  table[`GET ${api}`] = { status: 'update_available', path }
  table[`PUT ${api}`] = () => {
    const saved = { status: 'installed', path }
    table[`GET ${api}`] = saved
    return Response.json(saved)
  }
  const view = (app = await startApp(designer, table))
  await until(() => view.text().includes('The designer was updated in Shadows. Update the local copy?'))
  expect(view.text()).toContain('Claude designs with this project')
  expect(view.button('Install agent')).toBeUndefined()
  expect(view.button('Skip')).toBeUndefined()

  act(() => view.button('Later')!.click())
  expect(view.text()).toContain('Claude keeps using the local copy until you update it.')
  expect(view.text()).not.toContain('Update the local copy?')
  expect(view.calls).not.toContain(`PUT ${api}`)

  await act(async () => view.button('Update')!.click())
  await until(() => view.text().includes('Claude designer agent installed'))
  expect(view.bodies.at(-1)).toMatchObject({ action: 'update', command_id: expect.any(String) })
  expect(view.button('Update')).toBeUndefined()
})

it('an edited agent file offers no update', async () => {
  const table = answers()
  table[`GET ${api}`] = { status: 'conflict', path }
  const view = (app = await startApp(designer, table))
  await until(() => view.text().includes('Shadows could not use the existing agent path'))
  expect(view.button('Update')).toBeUndefined()
  expect(view.text()).not.toContain('Update the local copy?')
})

it('saves Codex designer additions separately from Planner instructions', async () => {
  const table = answers({ instructions: { body: 'Original Planner text', number: 3, created_at: '2026-12-10' } })
  const url = '/api/projects/p1/codex-designer-instructions'
  table[`GET ${url}`] = { base_prompt: 'Built-in design role', starter_skills: [{ name: 'screen-layout', version: 1, body: 'Layout guidance' }], project: null }
  table[`PUT ${url}`] = { body: 'Use large headings', number: 1, created_at: '2026-12-10' }
  table['GET /api/projects/p1/codex-designer-extensions'] = {
    skills: [], mcp: [], unsupported: [{ id: 'p', name: 'Plugin', reason: 'Disabled for this designer.' }],
  }
  const view = (app = await startApp(`${page}?agent_role=ui_ux&cli=codex`, table))
  const field = () => document.querySelector<HTMLTextAreaElement>('textarea[aria-label="Codex designer instructions"]')
  await until(() => field() !== null)
  await until(() => view.text().includes('Disabled for this designer.'))
  expect(view.text()).toContain('screen-layout')
  typeInto(field()!, 'Use large headings')
  act(() => view.button('Save designer instructions')!.click())
  await until(() => view.calls.includes(`PUT ${url}`))
  expect(view.bodies.at(-1)).toMatchObject({ body: 'Use large headings', command_id: expect.any(String) })
  expect(view.calls).not.toContain('PUT /api/projects/p1/planner-instructions')
  act(() => view.button('Planner')!.click())
  await until(() => document.querySelector('textarea[aria-label="Planner instructions"]') !== null)
  expect(document.querySelector<HTMLTextAreaElement>('textarea[aria-label="Planner instructions"]')?.value)
    .toBe('Original Planner text')
})
