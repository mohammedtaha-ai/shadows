import { beforeEach, expect, it, vi } from 'vitest'
import { useCloseSettings, useOpenSettings } from './index'

const navigate = vi.hoisted(() => vi.fn())
vi.mock('@tanstack/react-router', () => ({ useNavigate: () => navigate }))
beforeEach(() => navigate.mockClear())

it('rejects partial agent destinations and arbitrary redirect URLs', async () => {
  const { readExtensionReturn } = await import('./index')
  const source = {projectId:'p1',role:'planner',cli:'claude-code',panel:'access'}
  expect(readExtensionReturn(source)).toEqual(source)
  for (const bad of [{cli:'other'}, {projectId:'https://example.test'}, {panel:null}, {role:'missing'}]) {
    expect(readExtensionReturn({...source,...bad})).toBeUndefined()
  }
})

it('opens settings over the current route while preserving unrelated search', () => {
  useOpenSettings()('agents', 'aylul')
  const options = navigate.mock.calls[0]![0]
  expect(options.to).toBe('.')
  expect(options.search({ plan: 'plan-1', settings: 'general' })).toEqual({ plan: 'plan-1', settings: 'agents', agent: 'aylul' })
})
it('opening another section clears the selected agent', () => {
  useOpenSettings()('providers', 'aylul')
  expect(navigate.mock.calls[0]![0].search({ agent: 'old', plan: 'plan-1' })).toEqual({ plan: 'plan-1', settings: 'providers', agent: undefined })
})
it('closing settings clears only settings search keys', () => {
  useCloseSettings()()
  const options = navigate.mock.calls[0]![0]
  expect(options.to).toBe('.')
  expect(options.search({ settings: 'agents', agent: 'aylul', plan: 'plan-1' })).toEqual({ settings: undefined, agent: undefined, plan: 'plan-1' })
})

it('project settings choices drop unknown values and keep unrelated search', async () => {
  const { parseProjectSettingsSearch, useChangeProjectSettings } = await import('./index')
  expect(parseProjectSettingsSearch({ section: 'nope', agent_role: 'ui_ux', cli: 'codex', panel: 'access', setup: 'x' }))
    .toEqual({ setup: undefined, section: undefined, agent_role: 'ui_ux', cli: 'codex', panel: 'access' })
  useChangeProjectSettings()({ agent_role: 'planner' })
  expect(navigate.mock.calls[0]![0].search({ cli: 'codex', plan: 'plan-1' })).toEqual({ cli: 'codex', plan: 'plan-1', agent_role: 'planner' })
})
