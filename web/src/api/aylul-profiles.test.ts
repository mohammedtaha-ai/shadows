import { afterEach, expect, it, vi } from 'vitest'
import { saveAgent } from './aylul-profiles'
afterEach(() => vi.unstubAllGlobals())
it('agent updates preserve absent instructions and send explicit edited text', async () => {
  const bodies: unknown[] = []
  vi.stubGlobal('fetch', async (request: Request) => {
    expect(request.method).toBe('PUT')
    bodies.push(await request.json())
    return Response.json({ slug: 'work' })
  })
  const input = { name: 'Work', provider: 'p', default_model: 'm', outfit: 'moon', description: 'Description' }
  await saveAgent('work', 'cmd1', input)
  await saveAgent('work', 'cmd2', { ...input, instructions: '' })
  expect(bodies[0]).toEqual({ command_id: 'cmd1', ...input })
  expect(bodies[1]).toEqual({ command_id: 'cmd2', ...input, instructions: '' })
})
