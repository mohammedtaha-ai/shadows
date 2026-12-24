// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { NativeDetail, NativeItem, NativePage } from '@/api/native-extensions'
import { heldProject } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, typeInto, until } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => {
  app?.unmount()
  app = null
})

const row = (name: string, over: Partial<NativeItem> = {}): NativeItem => ({
  key: `k-${name}`, name, description: `${name} description`, kind: 'plugin', marketplace: 'official',
  revision: 'r1', installed: true, scope: 'user', availability: 'ready', ...over,
})
const listing = (items: NativeItem[]): NativePage => ({
  cli: 'claude-code', profile_id: 'p', profile_label: 'Default', snapshot: 's1', items, marketplaces: [], stale: false, status: 'ready',
})
const detail = (item: NativeItem, over: Partial<NativeDetail> = {}): NativeDetail => ({
  actions: [], components: [], impact: 'Applies to the whole profile.', inventory: 'complete', item, profile_id: 'p', profile_label: 'Default', ...over,
})
const search = () => new URLSearchParams(window.location.search)

it.each(['missing', 'timeout', 'replacement', 'updated'])('missing_package_can_be_revoked_from_agent_access %s', async mode => {
  const table = answers()
  table['GET /api/projects'] = [heldProject]
  const path = '/api/projects/p1/native-access/codex'
  const saved = { item_key: 'k1', item_revision: 'r2', role: 'ui_ux' }
  const other = { ...saved, role: 'planner' }
  const access = { project_id:'p1', cli:'codex', profile_id:'profile-a', revision:7,
    saved:[saved,other], rules:[], complete:false }
  table['GET ' + path] = access
  table['GET /api/extensions/native/codex/items/k1'] = mode === 'missing' || mode === 'timeout'
    ? () => Response.json({code:'NOT_FOUND',message:'Gone'}, {status:mode === 'missing' ? 404 : 504})
    : detail(row('Same', {key:mode === 'replacement' ? 'k2' : 'k1',revision:'r3'}),
        {profile_id:'profile-a',actions:['remove']})
  table['PUT ' + path] = () => {
    table['GET ' + path] = { ...access, revision:8, saved:[other] }
    return Response.json({ ...access, revision:8 })
  }
  const view = (app = await startApp('/projects/p1/settings?agent_role=ui_ux&cli=codex&panel=access', table))
  await until(() => !!view.button('Unavailable · k1'))
  act(() => view.button('Unavailable · k1')!.click())
  await until(() => !!view.button('Revoke access'))
  expect(view.button('Review removal')).toBeUndefined()
  act(() => view.button('Revoke access')!.click())
  await until(() => view.calls.filter(c=>c === 'GET ' + path).length >= 3)
  expect(view.bodies).toEqual([expect.objectContaining({ expected_profile:'profile-a', expected_revision:7,
    changes:[{...saved,enabled:false}] })])
  expect(view.calls.some(c=>c.startsWith('POST'))).toBe(false)
})

it('incomplete_inventory_never_promises_role_access', async () => {
  const unknown = row('Opaque')
  const parent = row('superpowers', { version: '5.0.0' })
  const planSkill = row('plan', { kind: 'skill', parent_key: parent.key })
  const debugSkill = row('debug', { kind: 'skill', parent_key: parent.key, availability: 'setup_required', reason: 'Needs a token.' })
  const table = answers()
  table['GET /api/projects'] = [heldProject]
  table['GET /api/extensions/native/claude-code'] = (request: Request) =>
    Response.json(listing(new URL(request.url).searchParams.get('q') === 'superpowers' ? [parent] : [unknown, parent]))
  table[`GET /api/extensions/native/claude-code/items/${unknown.key}`] = detail(unknown, { inventory: 'unknown' })
  table[`GET /api/extensions/native/claude-code/items/${parent.key}`] = detail(parent, { components: [planSkill, debugSkill] })
  table[`GET /api/extensions/native/claude-code/items/${planSkill.key}`] = detail(planSkill)
  const view = (app = await startApp('/extensions', table))
  await until(() => view.text().includes('Opaque'))

  act(() => document.querySelector<HTMLElement>(`[data-row-key="${unknown.key}"]`)!.click())
  await until(() => view.text().includes('Inventory unavailable'))
  expect(view.button('Save access')).toBeUndefined()
  expect(view.text()).not.toContain('0 skills')
  act(() => view.button('Back to Marketplace')!.click())
  await until(() => view.text().includes('superpowers'))

  typeInto(document.querySelector<HTMLInputElement>('input[type="search"]')!, 'superpowers')
  await until(() => !view.text().includes('Opaque') && document.querySelector(`[data-row-key="${parent.key}"]`) !== null)
  act(() => document.querySelector<HTMLElement>(`[data-row-key="${parent.key}"]`)!.click())
  await until(() => view.text().includes('Included skills'))
  expect(view.text()).toContain('Needs setup: Needs a token.')
  act(() => document.querySelector<HTMLElement>(`[data-row-key="${planSkill.key}"]`)!.click())
  await until(() => search().get('item') === planSkill.key)
  await until(() => view.text().includes('Included with a package'))
  act(() => view.button('Back to Previous extension')!.click())
  await until(() => view.text().includes('Included skills'))
  act(() => view.button('Back to Marketplace')!.click())
  await until(() => search().get('item') === null)
  const restoredSearch = document.querySelector<HTMLInputElement>('input[type="search"]')!
  expect(restoredSearch.value).toBe('superpowers')
  await until(() => document.activeElement === document.querySelector(`[data-row-key="${parent.key}"]`))
  expect(view.calls.filter(call => call.startsWith('POST '))).toEqual([])
})

it('an access rule reason waits for the access controls', async () => {
  const plugin = row('typescript-lsp')
  const table = answers()
  table['GET /api/projects'] = [heldProject]
  table['GET /api/extensions/native/claude-code'] = listing([plugin])
  table[`GET /api/extensions/native/claude-code/items/${plugin.key}`] =
    detail(plugin, { reason: 'Isolated access for this role has not been verified.' })
  const view = (app = await startApp(`/extensions?item=${plugin.key}`, table))
  await until(() => view.text().includes('Managed by Claude Code'))
  expect(view.text()).not.toContain('has not been verified')
})

it('missing_detail_keeps_the_selected_key', async () => {
  let attempts = 0
  const table = answers()
  table['GET /api/projects'] = [heldProject]
  table['GET /api/extensions/native/codex'] = { ...listing([]), cli: 'codex' }
  table['GET /api/extensions/native/codex/items/k1'] = () => {
    attempts += 1
    return attempts === 1
      ? Response.json({ code: 'NOT_FOUND', message: 'No such extension.' }, { status: 404 })
      : Response.json({ code: 'TIMEOUT', message: 'Codex did not answer.' }, { status: 422 })
  }
  const view = (app = await startApp('/extensions?cli=codex&item=k1', table))
  await until(() => view.text().includes('Extension unavailable'))
  expect(search().get('item')).toBe('k1')
  expect(view.button('Install in Codex')).toBeUndefined()
  expect(view.button('Back to Marketplace')).toBeDefined()
  act(() => view.button('Retry')!.click())
  await until(() => view.text().includes('Codex did not answer.'))
  expect(view.text()).toContain('Extension unavailable')
  expect(search().get('item')).toBe('k1')
  act(() => view.button('Back to Marketplace')!.click())
  await until(() => search().get('item') === null)
})
