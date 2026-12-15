import { infiniteQueryOptions, queryOptions, type QueryClient } from '@tanstack/react-query'
import { retryLost } from './error'
import type { components } from './schema'
import { client, DAEMON_URL, unwrap } from './transport'

export type NativeCli = components['schemas']['NativeCli']
export type NativeTab = components['schemas']['NativeTab']
export type NativePage = components['schemas']['NativePage']
export type NativeItem = components['schemas']['NativeItem']
export type NativeDetail = components['schemas']['NativeDetail']
export type NativeMarketplace = components['schemas']['NativeMarketplace']
export type NativeOrder = components['schemas']['NativeOrder']

/** One marketplace of the catalog, and the order Core reads it in; none is the whole catalog. */
export type NativeListing = { marketplace: string; order?: NativeOrder }

/** Core's limits on a catalog read: a search of at most 160 characters, 40 rows a page. */
const SEARCH_LIMIT = 160
const PAGE_ROWS = 40
/** The first rows a publisher section shows. */
export const SECTION_ROWS = 6

/** Where the next page continues: the cursor, and the snapshot and profile the first page named. */
type Continuation = { cursor: string; snapshot: string; profile: string }

export const nativeKeys = {
  all: ['native-extensions'] as const,
  pages: (cli: NativeCli, tab: NativeTab, q: string, scope?: NativeListing) =>
    ['native-extensions', DAEMON_URL, cli, tab, q.trim().slice(0, SEARCH_LIMIT), ...(scope === undefined ? [] : [scope.marketplace, scope.order ?? 'name'])] as const,
  sections: (cli: NativeCli) => ['native-extensions', DAEMON_URL, cli, 'section'] as const,
  section: (cli: NativeCli, scope: NativeListing) => ['native-extensions', DAEMON_URL, cli, 'section', scope.marketplace, scope.order ?? 'name'] as const,
  detail: (cli: NativeCli, item: string) => ['native-extensions', DAEMON_URL, cli, 'detail', item] as const,
}

function readPage(cli: NativeCli, tab: NativeTab, q: string, signal: AbortSignal | undefined, cursor?: string, refresh?: boolean, scope?: NativeListing, limit = PAGE_ROWS) {
  const search = q.trim().slice(0, SEARCH_LIMIT)
  return unwrap(client.GET('/api/extensions/native/{cli}', {
    params: {
      path: { cli },
      query: {
        tab,
        q: search === '' ? undefined : search,
        cursor,
        limit,
        marketplace: scope?.marketplace,
        order: scope?.order,
        refresh: refresh === true ? true : undefined,
      },
    },
    signal,
  }))
}

/** One provider's catalog, page by page. A page from another snapshot or profile is refused, never joined. */
export function nativePages(cli: NativeCli, tab: NativeTab, q: string, scope?: NativeListing) {
  return infiniteQueryOptions({
    queryKey: nativeKeys.pages(cli, tab, q, scope),
    initialPageParam: undefined as Continuation | undefined,
    queryFn: async ({ pageParam, signal }): Promise<NativePage> => {
      const page = await readPage(cli, tab, q, signal, pageParam?.cursor, undefined, scope)
      if (pageParam !== undefined && (page.snapshot !== pageParam.snapshot || page.profile_id !== pageParam.profile)) {
        throw new Error('The catalog changed while it was loading. Reload the list.')
      }
      return page
    },
    getNextPageParam: (page): Continuation | undefined =>
      page.next == null ? undefined : { cursor: page.next, snapshot: page.snapshot, profile: page.profile_id },
    retry: retryLost,
    staleTime: 30_000,
  })
}

/** Reads the first page past Core's in-memory cache and replaces every loaded page with it. */
export async function refreshNativePages(queryClient: QueryClient, cli: NativeCli, tab: NativeTab, q: string, scope?: NativeListing): Promise<void> {
  const page = await readPage(cli, tab, q, undefined, undefined, true, scope)
  queryClient.setQueryData(nativeKeys.pages(cli, tab, q, scope), { pages: [page], pageParams: [undefined] })
  // The refresh read renewed Core's cache, so the sections read it again from there.
  await queryClient.invalidateQueries({ queryKey: nativeKeys.sections(cli) })
}

/** The first rows of one marketplace, for its section of the catalog. */
export function nativeSectionQuery(cli: NativeCli, scope: NativeListing) {
  return queryOptions({
    queryKey: nativeKeys.section(cli, scope),
    queryFn: ({ signal }): Promise<NativePage> => readPage(cli, 'marketplace', '', signal, undefined, undefined, scope, SECTION_ROWS),
    retry: retryLost,
    staleTime: 30_000,
  })
}

/** One extension by its opaque key: its components, who manages it and what a change would touch. Core's 404 and timeouts are final, never retried into a stale answer. */
export function nativeDetailQuery(cli: NativeCli, item: string) {
  return queryOptions({
    queryKey: nativeKeys.detail(cli, item),
    queryFn: ({ signal }): Promise<NativeDetail> =>
      unwrap(client.GET('/api/extensions/native/{cli}/items/{item}', { params: { path: { cli, item } }, signal })),
    retry: retryLost,
    staleTime: 30_000,
  })
}
