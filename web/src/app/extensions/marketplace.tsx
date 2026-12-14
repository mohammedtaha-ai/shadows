import { useInfiniteQuery, useQueryClient } from '@tanstack/react-query'
import { Check, Plus } from 'lucide-react'
import { useState } from 'react'
import { ApiError } from '@/api/error'
import { type NativeCli, type NativeItem, type NativePage, type NativeTab, nativePages, refreshNativePages } from '@/api/native-extensions'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'

/** What each non-ready page status means for the person, in the order Core defines them. */
const STATUS_LINE: Record<Exclude<NativePage['status'], 'ready'>, (cli: string) => string> = {
  unavailable: cli => `${cli} is not available on this computer.`,
  timeout: cli => `${cli} did not answer in time.`,
  unsupported: cli => `This version of ${cli} cannot list extensions.`,
  setup_required: cli => `${cli} needs setup before it can list extensions.`,
  invalid_output: cli => `${cli} gave a list Shadows could not read.`,
}

export function Marketplace({ cli, name, tab, q, onClear, onOpen }: { cli: NativeCli; name: string; tab: NativeTab; q: string; onClear: () => void; onOpen: (key: string) => void }) {
  const queryClient = useQueryClient()
  const pages = useInfiniteQuery(nativePages(cli, tab, q))
  const [refreshing, setRefreshing] = useState(false)
  const [refreshError, setRefreshError] = useState<Error | null>(null)

  const refresh = async () => {
    setRefreshing(true)
    setRefreshError(null)
    try {
      await refreshNativePages(queryClient, cli, tab, q)
    } catch (error) {
      setRefreshError(error instanceof Error ? error : new Error('Refresh failed.'))
    } finally {
      setRefreshing(false)
    }
  }

  if (pages.isPending) return <SkeletonContent label={`Loading ${name} extensions…`} layout="cards" />

  if (pages.error !== null && pages.data === undefined) {
    const expired = pages.error instanceof ApiError && pages.error.problem.kind === 'daemon' && pages.error.problem.code === 'INVALID_CURSOR'
    return (
      <div className="space-y-3">
        <ErrorLine error={pages.error} />
        <Button type="button" variant="outline" size="sm" disabled={pages.isFetching} onClick={() => { void (expired ? refresh() : pages.refetch()) }}>
          {expired ? 'Start over' : 'Retry'}
        </Button>
      </div>
    )
  }

  const loaded = pages.data?.pages ?? []
  const first = loaded[0]
  if (first === undefined) return null
  const items = loaded.flatMap(page => page.items)
  const featured = first.featured_key == null ? undefined : items.find(item => item.key === first.featured_key)

  if (first.status !== 'ready') {
    return (
      <div className="space-y-3" role="status">
        <p className="text-sm">{STATUS_LINE[first.status](name)}</p>
        {first.reason != null && <p dir="auto" className="text-xs text-muted-foreground">{first.reason}</p>}
        <p className="text-xs text-faint-foreground">The other command line keeps working.</p>
        <Button type="button" variant="outline" size="sm" disabled={refreshing} onClick={() => { void refresh() }}>
          {first.status === 'timeout' ? 'Retry' : 'Refresh'}
        </Button>
        {refreshError !== null && <ErrorLine error={refreshError} />}
      </div>
    )
  }

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-muted-foreground">
        <span>
          <span dir="auto">{first.profile_label}</span> · {items.length} {items.length === 1 ? 'extension' : 'extensions'} loaded
          {pages.hasNextPage ? ', more available' : ''}
        </span>
        <Button type="button" variant="ghost" size="sm" disabled={refreshing || pages.isFetching} onClick={() => { void refresh() }}>
          Refresh list
        </Button>
      </div>
      {first.stale && (
        <p role="status" className="rounded-lg border border-border px-3 py-2 text-xs text-muted-foreground">
          This is the last list Shadows saved. Refresh to read {name} again.
        </p>
      )}
      {refreshError !== null && <ErrorLine error={refreshError} />}
      {featured !== undefined && (
        <section aria-label="Featured" className="surface-panel rounded-lg p-4">
          <ItemRow item={featured} onOpen={onOpen} />
        </section>
      )}
      {items.length === 0 ? (
        <div role="status" className="space-y-2 text-sm">
          {q.trim() === ''
            ? <p>{tab === 'installed' ? `Nothing is installed in ${name} yet.` : `${name} lists no ${tab === 'skills' ? 'skills' : tab === 'mcp' ? 'MCP servers' : 'extensions'}.`}</p>
            : <>
              <p>No extensions match <span dir="auto" className="font-medium">{q.trim()}</span>.</p>
              <Button type="button" variant="outline" size="sm" onClick={onClear}>Clear search</Button>
            </>}
        </div>
      ) : (
        <ul className="grid gap-3 sm:grid-cols-2">
          {items.map(item => (
            <li key={item.key} className="surface-panel min-w-0 rounded-lg">
              <ItemRow item={item} onOpen={onOpen} />
            </li>
          ))}
        </ul>
      )}
      {pages.error !== null && <ErrorLine error={pages.error} />}
      {pages.hasNextPage && (
        <Button type="button" variant="outline" size="sm" disabled={pages.isFetchingNextPage} onClick={() => { void pages.fetchNextPage() }}>
          {pages.error !== null ? 'Retry loading more' : 'Load more'}
        </Button>
      )}
    </div>
  )
}

/** Provider copy is text only: no markup, no remote image. The icon is a local letter. The whole row opens the extension. */
export function ItemRow({ item, onOpen }: { item: NativeItem; onOpen: (key: string) => void }) {
  return (
    <button
      type="button"
      data-row-key={item.key}
      onClick={() => onOpen(item.key)}
      className="flex w-full min-w-0 gap-3 rounded-lg p-3 text-left outline-none hover:bg-muted/40 focus-visible:ring-3 focus-visible:ring-ring/50"
    >
      <span aria-hidden className="flex size-9 shrink-0 items-center justify-center rounded-lg bg-muted text-sm font-medium text-muted-foreground">
        {[...item.name.trim()][0]?.toUpperCase() ?? '?'}
      </span>
      <span className="block min-w-0 space-y-1">
        <span className="flex flex-wrap items-center gap-x-2 text-sm font-medium">
          <span dir="auto" className="break-words">{item.name}</span>
          {item.installed && (
            <span className="inline-flex items-center gap-1 text-xs font-normal text-muted-foreground">
              <Check aria-hidden className="size-3" />
              Installed
            </span>
          )}
        </span>
        <span dir="auto" className="block line-clamp-2 text-xs text-muted-foreground">{item.description}</span>
        <span className="block text-xs text-faint-foreground">
          <span dir="auto">{item.marketplace}</span>
          {item.version != null && <> · v{item.version}</>}
        </span>
      </span>
      {!item.installed && item.kind === 'plugin' && <Plus aria-hidden className="ml-auto size-4 shrink-0 self-center text-muted-foreground" />}
    </button>
  )
}
