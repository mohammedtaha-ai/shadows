import { QueryClient } from '@tanstack/react-query'
import { afterEach, expect, it, vi } from 'vitest'
import { type NativePage, nativeDetailQuery, nativePages, nativeSectionQuery, refreshNativePages } from './native-extensions'

afterEach(() => vi.unstubAllGlobals())

const page = (over: Partial<NativePage> = {}): NativePage => ({
  cli: 'codex', profile_id: 'profile-a', profile_label: 'Default', snapshot: 's1', items: [], marketplaces: [], stale: false, status: 'ready', ...over,
})

function serve(answer: (query: URLSearchParams) => NativePage) {
  const seen: { path: string; query: URLSearchParams }[] = []
  vi.stubGlobal('fetch', async (request: Request) => {
    const url = new URL(request.url)
    seen.push({ path: url.pathname, query: url.searchParams })
    return Response.json(answer(url.searchParams))
  })
  return seen
}

it('reads one page with a trimmed, bounded search and Core\'s default page size', async () => {
  const seen = serve(() => page())
  await new QueryClient().fetchInfiniteQuery(nativePages('codex', 'marketplace', `  ${'a'.repeat(200)}  `))
  expect(seen[0]!.path).toBe('/api/extensions/native/codex')
  expect(seen[0]!.query.get('tab')).toBe('marketplace')
  expect(seen[0]!.query.get('q')).toBe('a'.repeat(160))
  expect(seen[0]!.query.get('limit')).toBe('40')
  expect(seen[0]!.query.has('cursor')).toBe(false)
  expect(seen[0]!.query.has('refresh')).toBe(false)
})

it('continues from the cursor and refuses a page from another snapshot', async () => {
  const queryClient = new QueryClient()
  serve(query => query.get('cursor') === null ? page({ next: 'c1' }) : page({ snapshot: 's2' }))
  const options = nativePages('claude-code', 'installed', '')
  await expect(queryClient.fetchInfiniteQuery({ ...options, pages: 2 })).rejects.toThrow('catalog changed')
})

it('refresh reads past the cache and replaces every loaded page', async () => {
  const queryClient = new QueryClient()
  const seen = serve(query => page({ snapshot: query.get('refresh') === 'true' ? 'fresh' : 's1', next: 'c1' }))
  const options = nativePages('codex', 'marketplace', '')
  await queryClient.fetchInfiniteQuery(options)
  await refreshNativePages(queryClient, 'codex', 'marketplace', '')
  expect(seen.at(-1)!.query.get('refresh')).toBe('true')
  expect(queryClient.getQueryData(options.queryKey)).toMatchObject({ pages: [{ snapshot: 'fresh' }], pageParams: [undefined] })
})

it('reads one extension by its opaque key, encoded as one path segment', async () => {
  const seen: string[] = []
  vi.stubGlobal('fetch', async (request: Request) => {
    seen.push(new URL(request.url).pathname)
    return Response.json({ actions: [], components: [], impact: 'Applies to the profile.', inventory: 'unknown', item: { key: 'a/b' }, profile_id: 'p', profile_label: 'Default' })
  })
  const detail = await new QueryClient().fetchQuery(nativeDetailQuery('claude-code', 'a/b'))
  expect(seen).toEqual(['/api/extensions/native/claude-code/items/a%2Fb'])
  expect(detail.inventory).toBe('unknown')
})

it('reads one marketplace by name and order, and a section reads only its first rows', async () => {
  const queryClient = new QueryClient()
  const seen = serve(() => page())
  await queryClient.fetchInfiniteQuery(nativePages('claude-code', 'marketplace', '', { marketplace: 'official', order: 'installs' }))
  await queryClient.fetchQuery(nativeSectionQuery('claude-code', { marketplace: 'directory' }))
  expect(seen[0]!.query.get('marketplace')).toBe('official')
  expect(seen[0]!.query.get('order')).toBe('installs')
  expect(seen[0]!.query.get('limit')).toBe('40')
  expect(seen[1]!.query.get('marketplace')).toBe('directory')
  expect(seen[1]!.query.has('order')).toBe(false)
  expect(seen[1]!.query.get('limit')).toBe('6')
})
