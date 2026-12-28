import { afterEach, expect, it, vi } from 'vitest'
import { projectStateQuery } from './project-state'

afterEach(() => vi.unstubAllGlobals())

it('the_state_read_sends_part_id_only_when_asked', async () => {
  const fetch = vi.fn(async (_request: Request) => Response.json({}))
  vi.stubGlobal('fetch', fetch)
  const run = (query: ReturnType<typeof projectStateQuery>) =>
    (query.queryFn as () => Promise<unknown>)()
  await run(projectStateQuery('p1'))
  await run(projectStateQuery('p1', 'web'))
  const urls = fetch.mock.calls.map(([request]) => {
    const url = new URL(request.url)
    return url.pathname + url.search
  })
  expect(urls).toEqual(['/api/projects/p1/state', '/api/projects/p1/state?part_id=web'])
})
