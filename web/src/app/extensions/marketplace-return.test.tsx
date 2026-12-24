// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { answers } from '@/test/fake-daemon'
import { heldProject } from '@/test/contract-fixtures'
import { startApp, typeInto, until, type TestApp } from '@/test/test-app'

let app: TestApp
afterEach(() => app?.unmount())
const field = () => document.querySelector<HTMLTextAreaElement>('textarea[aria-label="Codex designer instructions"]')
const click = (name:string) => act(() => app.button(name)!.click())
const page = '/projects/p1/settings'
const params = () => new URLSearchParams(location.search)

it.each(['removed','retained','role'])('return_never_substitutes_a_removed_destination %s', async mode => {
  const other = { ...heldProject, id: 'p2' }
  const table = answers()
  table['GET /api/projects'] = [heldProject]
  table['GET /api/projects'] = [heldProject,other]
  table['GET /api/projects/p1/codex-designer-instructions'] = { base_prompt:'Built in', starter_skills:[], project:null }
  table['GET /api/projects/p1/codex-designer-extensions'] = { skills:[],mcp:[],unsupported:[] }
  app = await startApp(page + '?agent_role=ui_ux&cli=codex&panel=instructions',table)
  await until(() => !!field())
  typeInto(field()!, 'Keep the existing layout')
  click('Browse marketplace')
  await until(() => app.path() === '/extensions' && !!app.button('Back to agent'))
  expect(location.href).not.toContain('layout')
  expect(params().get('cli')).toBe('codex')
  click('Claude Code')
  await until(() => params().get('cli') === 'claude-code')
  if (mode === 'removed' || mode === 'role') {
    if (mode === 'removed') table['GET /api/projects'] = [other]
    else table['GET /api/projects/p1/conversation-roles'] = {roles:[]}
    await act(async () => { await app.queryClient.invalidateQueries() })
    await until(() => app.text().includes(mode === 'removed' ? 'Project unavailable' : 'Agent unavailable'))
    expect(app.button('Back to agent')).toBeUndefined()
    expect(app.calls.some(c => c.startsWith('PUT /api/projects/p2/'))).toBe(false)
    return
  }
  click('Back to agent')
  await until(() => app.path() === page && !!field())
  expect(params().get('panel')).toBe('access')
  expect(params().get('cli')).toBe('codex')
  expect(params().get('agent_role')).toBe('ui_ux')
  expect(field()!.value).toBe('Keep the existing layout')
  const event = new Event('beforeunload', {cancelable:true})
  window.dispatchEvent(event)
  expect(event.defaultPrevented).toBe(true)
})
