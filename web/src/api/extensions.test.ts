import { QueryClient } from '@tanstack/react-query'
import { afterEach, expect, it, vi } from 'vitest'
import { extensionKeys, invalidateLibraryViews, saveMcp, saveProjectExtensionAnswer, type AgentExtensions } from './extensions'
afterEach(() => vi.unstubAllGlobals())
it('MCP creation and editing use generated routes and preserve absent secret values', async () => {
  const calls: { method: string; path: string; body: unknown }[] = []
  vi.stubGlobal('fetch', async (request: Request) => {
    calls.push({ method: request.method, path: new URL(request.url).pathname, body: await request.json() })
    return Response.json({ id: 'm1', name: 'tools', description: '', transport: { type: 'http', url: 'https://example.com', headers: [] } })
  })
  await saveMcp(null, 'create', { name: 'tools', transport: { type: 'http', url: 'https://example.com', headers: [{ name: 'Authorization', value: 'Synthetic bearer' }] } })
  await saveMcp('m1', 'edit', { name: 'tools', transport: { type: 'http', url: 'https://example.com/new', headers: [{ name: 'Authorization' }] } })
  expect(calls[0]).toMatchObject({ method: 'POST', path: '/api/aylul/extensions/mcp', body: { command_id: 'create' } })
  expect(calls[1]).toEqual({ method: 'PUT', path: '/api/aylul/extensions/mcp/m1', body: { command_id: 'edit', name: 'tools', transport: { type: 'http', url: 'https://example.com/new', headers: [{ name: 'Authorization' }] } } })
})
const item = (id: string, enabled: boolean) => ({ id, name: id, description: '', enabled }) as AgentExtensions['skills'][number]
const view = (): AgentExtensions => ({ plugins: [], skills: [item('s1', false), item('s2', false)], mcp: [] })
it("a saved project switch replaces only its item in its project's view", async () => {
  const client = new QueryClient()
  client.setQueryData(extensionKeys.project('p1'), view())
  client.setQueryData(extensionKeys.project('p2'), view())
  await saveProjectExtensionAnswer(client, 'p1', 'skill', item('s1', true))
  const p1 = client.getQueryData<AgentExtensions>(extensionKeys.project('p1'))
  expect(p1?.skills).toEqual([item('s1', true), item('s2', false)])
  expect(client.getQueryData(extensionKeys.project('p2'))).toEqual(view())
})
it('invalidateLibraryViews refreshes the library, every agent and every project', async () => {
  const client = new QueryClient()
  const keys = [extensionKeys.library(), extensionKeys.agent('a'), extensionKeys.project('p1')]
  for (const key of keys) client.setQueryData(key, view())
  await invalidateLibraryViews(client)
  for (const key of keys) expect(client.getQueryState(key)?.isInvalidated).toBe(true)
})
