// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { NativeCli, NativeDetail, NativeItem, NativePage } from '@/api/native-extensions'
import { answers } from '@/test/fake-daemon'
import { projectFixture } from '@/test/contract-fixtures'
import { startApp, until, type TestApp } from '@/test/test-app'

type ProjectRole = 'planner' | 'ui_ux'
let app: TestApp
afterEach(() => { app?.unmount(); sessionStorage.clear() })

const click = (name: string) => act(() => app.button(name)!.click())
const row = (name: string, over: Partial<NativeItem> = {}): NativeItem => ({
  key: `k-${name}`, name, description: `${name} description`, kind: 'plugin', marketplace: 'official',
  revision: 'r1', installed: false, scope: 'profile', availability: 'ready', ...over,
})
const page = (cli: NativeCli, items: NativeItem[], over: Partial<NativePage> = {}): NativePage => ({
  cli, profile_id: 'profile-a', profile_label: 'Dedicated', snapshot: 's1', items, marketplaces: [], stale: false, status: 'ready', ...over,
})
const detail = (item: NativeItem, over: Partial<NativeDetail> = {}): NativeDetail => ({
  item, profile_id: 'profile-a', profile_label: 'Dedicated', inventory: 'complete', components: [],
  impact: 'Profile only', actions: [], ...over,
})
const rowButton = (key: string) => document.querySelector<HTMLElement>(`[data-row-key="${key}"]`)

/** A synthetic project p1 with a two-page catalog for `cli`. The second page holds the row the journey opens. */
function daemon(cli: NativeCli) {
  const table = answers()
  // Access is chosen item by item only where the project holds its agents to a list.
  table['GET /api/projects'] = [{ ...projectFixture, agent_tools: 'focused' }]
  const first = row('First'), second = row('Second page item', { key: 'k-second' })
  const root = `/api/extensions/native/${cli}`
  table['GET ' + root] = (request: Request) => Response.json(
    new URL(request.url).searchParams.get('cursor') === null ? page(cli, [first], { next: 'c2' }) : page(cli, [second]))
  table[`GET ${root}/items/${second.key}`] = detail(second)
  table[`GET /api/projects/p1/native-access/${cli}`] = { project_id: 'p1', profile_id: 'profile-a', cli, revision: 1,
    complete: true, saved: [], rules: [] }
  table['GET /api/projects/p1/planner-extensions'] = { skills: [], mcp: [], plugins: [] }
  table['GET /api/projects/p1/codex-designer-instructions'] = { base_prompt: 'Built in', starter_skills: [], project: null }
  table['GET /api/projects/p1/codex-designer-extensions'] = { skills: [], mcp: [], unsupported: [] }
  return { table, second }
}

/** One agent, from its settings to a second-page extension and back, by keyboard-reachable buttons only. */
async function runAgentJourney(cli: NativeCli, role: ProjectRole): Promise<void> {
  const { table, second } = daemon(cli)
  app = await startApp(`/projects/p1/settings?section=agents&agent_role=${role}&cli=${cli}&panel=access`, table)
  await until(() => !!app.button('Browse marketplace'))
  click('Browse marketplace')
  await until(() => app.path() === '/extensions' && !!app.button('Load more'))
  expect(new URLSearchParams(location.search).get('cli')).toBe(cli)
  click('Load more')
  await until(() => !!rowButton(second.key))

  rowButton(second.key)!.focus()
  act(() => rowButton(second.key)!.click())
  await until(() => app.text().includes('Profile only'))
  expect(app.button('Back to agent')).toBeDefined()
  click('Back to Marketplace')
  await until(() => document.activeElement === rowButton(second.key))
  expect(app.button('Load more')).toBeUndefined()

  click('Back to agent')
  await until(() => app.path() === `/projects/p1/settings` && !!app.button('Browse marketplace'))
  const search = new URLSearchParams(location.search)
  expect([search.get('agent_role'), search.get('cli'), search.get('panel')]).toEqual([role, cli, 'access'])
  expect(app.calls.filter(c => c.includes('/changes') && c.startsWith('POST'))).toHaveLength(0)
  expect(app.calls.some(c => c.startsWith('PUT '))).toBe(false)
}

it.each<[NativeCli, ProjectRole]>([
  ['claude-code', 'planner'], ['codex', 'planner'], ['claude-code', 'ui_ux'], ['codex', 'ui_ux'],
])('agent_marketplace_keyboard_round_trip %s %s', async (cli, role) => {
  await runAgentJourney(cli, role)
})

it('a removed project cancels the round trip and never writes to another', async () => {
  const { table } = daemon('codex')
  table['GET /api/projects'] = [{ ...projectFixture, agent_tools: 'focused' }, { ...projectFixture, id: 'p2' }]
  app = await startApp('/projects/p1/settings?section=agents&agent_role=ui_ux&cli=codex&panel=access', table)
  await until(() => !!app.button('Browse marketplace'))
  click('Browse marketplace')
  await until(() => !!app.button('Back to agent'))
  table['GET /api/projects'] = [{ ...projectFixture, id: 'p2' }]
  await act(async () => { await app.queryClient.invalidateQueries() })
  await until(() => app.text().includes('Project unavailable'))
  expect(app.button('Back to agent')).toBeUndefined()
  expect(app.calls.filter(c => c.includes('/changes') && c.startsWith('POST'))).toHaveLength(0)
  expect(app.calls.some(c => c.startsWith('PUT /api/projects/p2/'))).toBe(false)
})

it('Escape cancels an installation review without sending a change', async () => {
  const table = answers()
  const kit = row('Kit')
  table['GET /api/extensions/native/codex'] = page('codex', [kit])
  table['GET /api/extensions/native/codex/items/k-Kit'] = detail(kit, { actions: ['install'] })
  app = await startApp('/extensions?cli=codex&item=k-Kit', table)
  await until(() => !!app.button('Review installation'))
  click('Review installation')
  const confirm = app.button('Install in Codex')!
  expect(document.activeElement).toBe(confirm)
  act(() => { confirm.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })) })
  await until(() => !app.button('Install in Codex'))
  expect(app.button('Review installation')).toBeDefined()
  expect(app.calls.filter(c => c.startsWith('POST'))).toHaveLength(0)
})

it('a missing provider, long Arabic names and a failed detail stay readable and reachable', async () => {
  const table = answers()
  const long = row('إضافة تصميم الواجهات الطويلة جدا '.repeat(6))
  table['GET /api/extensions/native/claude-code'] = page('claude-code', [long])
  table['GET /api/extensions/native/codex'] = page('codex', [], { status: 'unavailable' })
  table[`GET /api/extensions/native/claude-code/items/${long.key}`] = () => Response.json({ code: 'NOT_FOUND', message: 'Gone' }, { status: 404 })
  app = await startApp('/extensions?cli=claude-code', table)
  await until(() => !!rowButton(long.key))
  expect(rowButton(long.key)!.querySelector('[dir="auto"]')).not.toBeNull()
  click('Codex')
  await until(() => app.text().includes('Codex is not available on this computer.'))
  expect(app.button('Claude Code')).toBeDefined()
  click('Claude Code')
  await until(() => !!rowButton(long.key))
  act(() => rowButton(long.key)!.click())
  await until(() => app.text().includes('Extension unavailable'))
  expect(app.button('Retry')).toBeDefined()
  expect(app.button('Account menu')).toBeDefined()
})
