import { useInfiniteQuery, useQuery, useQueryClient } from '@tanstack/react-query'
import { ArrowLeft, ArrowRight, ArrowUpRight, CircleCheck, Laptop, Package, Plus, RefreshCw, Server, Sparkles, Zap } from 'lucide-react'
import type { CSSProperties } from 'react'
import { useState } from 'react'
import { cn } from 'cn'
import { ApiError } from '@/api/error'
import {
  type NativeCli, type NativeItem, type NativeListing, type NativeMarketplace, type NativePage, type NativeTab,
  SECTION_ROWS, nativePages, nativeSectionQuery, refreshNativePages,
} from '@/api/native-extensions'
import { Button } from '@/components/ui/button'
import { Skeleton } from '@/components/ui/skeleton'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { ErrorLine } from '../error-line'

/** What each non-ready page status means for the person, in the order Core defines them. */
const STATUS_LINE: Record<Exclude<NativePage['status'], 'ready'>, (cli: string) => string> = {
  unavailable: cli => `${cli} is not available on this computer.`,
  timeout: cli => `${cli} did not answer in time.`,
  unsupported: cli => `This version of ${cli} cannot list extensions.`,
  setup_required: cli => `${cli} needs setup before it can list extensions.`,
  invalid_output: cli => `${cli} gave a list Shadows could not read.`,
}

const HEADING: Record<NativeTab, string> = { marketplace: 'All extensions', installed: 'Installed plugins', skills: 'Skills', mcp: 'MCP servers' }

/** A local pictogram per kind, tinted from the theme. Provider copy never supplies an image. */
const PICTURE: Record<NativeItem['kind'], { Icon: typeof Package; tone: string }> = {
  plugin: { Icon: Package, tone: 'var(--accent-line)' },
  skill: { Icon: Zap, tone: 'var(--warning)' },
  mcp: { Icon: Server, tone: 'var(--success)' },
}

export function ItemPicture({ kind, size = 'md' }: { kind: NativeItem['kind']; size?: 'sm' | 'md' | 'lg' }) {
  const { Icon, tone } = PICTURE[kind]
  return (
    <span
      aria-hidden
      style={{ '--tone': tone } as CSSProperties}
      className={cn(
        'flex shrink-0 items-center justify-center bg-[color-mix(in_srgb,var(--tone)_12%,var(--card))] text-(--tone) shadow-[inset_0_0_0_1px_color-mix(in_srgb,var(--tone)_21%,transparent)]',
        size === 'sm' && 'size-[34px] rounded-xl [&_svg]:size-[18px]',
        size === 'md' && 'size-[39px] rounded-xl [&_svg]:size-[21px]',
        size === 'lg' && 'size-11 rounded-2xl sm:size-[55px] [&_svg]:size-7',
      )}
    >
      <Icon strokeWidth={1.85} />
    </span>
  )
}

export function Marketplace({ cli, name, tab, q, onClear, onOpen, onAgentAccess }: {
  cli: NativeCli; name: string; tab: NativeTab; q: string; onClear: () => void; onOpen: (key: string) => void
  /** Where Agent access leads, when a live project is known; the link is hidden otherwise. */
  onAgentAccess?: () => void
}) {
  const queryClient = useQueryClient()
  // One marketplace opened from the sections; a search always reads the whole catalog.
  const [opened, setOpened] = useState<NativeListing | null>(null)
  const searching = q.trim() !== ''
  const scope = tab === 'marketplace' && !searching && opened !== null ? opened : undefined
  const pages = useInfiniteQuery(nativePages(cli, tab, q, scope))
  // A read can take Core up to two minutes; the flag names the list it reads, so a provider or
  // search change while it runs does not show the new list as refreshing.
  const listKey = JSON.stringify([cli, tab, q, scope])
  const [refreshingKey, setRefreshingKey] = useState<string | null>(null)
  const refreshing = refreshingKey === listKey
  const [refreshError, setRefreshError] = useState<Error | null>(null)

  const refresh = async () => {
    setRefreshingKey(listKey)
    setRefreshError(null)
    try {
      await refreshNativePages(queryClient, cli, tab, q, scope)
    } catch (error) {
      setRefreshError(error instanceof Error ? error : new Error('Refresh failed.'))
    } finally {
      setRefreshingKey(current => current === listKey ? null : current)
    }
  }

  const loading = <CatalogSkeleton label={`Loading ${name} extensions…`} />
  if (pages.isPending) return loading

  if (pages.error !== null && pages.data === undefined) {
    if (pages.isFetching || refreshing) return loading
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
  // A background reread of the shown list spins the same icon; loading more pages does not.
  const spinning = refreshing || pages.isRefetching
  const featured = first.featured_key == null ? undefined : items.find(item => item.key === first.featured_key)
  const listed = featured === undefined ? items : items.filter(item => item.key !== featured.key)
  const sectioned = tab === 'marketplace' && !searching && scope === undefined && first.marketplaces.length > 0
  const heading = searching ? 'Search results' : scope !== undefined ? scope.marketplace : HEADING[tab]

  if (first.status !== 'ready') {
    if (refreshing) return loading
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
    <div className="@container">
      {featured !== undefined && <Featured item={featured} onOpen={onOpen} />}
      {first.stale && (
        <p role="status" className="mb-3 rounded-lg border border-border px-3 py-2 text-xs text-muted-foreground">
          This is the last list Shadows saved. Refresh to read {name} again.
        </p>
      )}
      <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-1">
        {sectioned ? <span /> : (
          <div className="flex min-w-0 items-center gap-1">
            {scope !== undefined && (
              <Button type="button" variant="ghost" size="sm" className="-ml-2 text-accent-line" onClick={() => setOpened(null)}>
                <ArrowLeft aria-hidden />
                All marketplaces
              </Button>
            )}
            <h2 dir="auto" className="min-w-0 text-base font-semibold tracking-[-0.15px] break-words">{heading}</h2>
          </div>
        )}
        <div className="flex items-center gap-1">
          <Tooltip>
            <TooltipTrigger render={
              <Button
                type="button"
                variant="ghost"
                size="icon-sm"
                aria-label="Refresh list"
                aria-busy={spinning}
                className="text-muted-foreground data-disabled:opacity-60 pointer-coarse:size-11"
                disabled={spinning || pages.isFetching}
                focusableWhenDisabled
                onClick={() => { void refresh() }}
              >
                <RefreshCw aria-hidden className={cn(spinning && 'motion-safe:animate-spin')} />
              </Button>
            } />
            <TooltipContent side="bottom">Refresh list</TooltipContent>
          </Tooltip>
          {onAgentAccess !== undefined && (
            <Button type="button" variant="ghost" size="sm" className="text-accent-line" onClick={onAgentAccess}>
              Agent access
              <ArrowRight aria-hidden />
            </Button>
          )}
        </div>
      </div>
      {refreshError !== null && <ErrorLine error={refreshError} />}
      {sectioned ? (
        <Sections cli={cli} name={name} marketplaces={first.marketplaces} onOpen={onOpen} onShowAll={setOpened} />
      ) : listed.length === 0 ? (
        <div role="status" className="space-y-2 py-9 text-center">
          {q.trim() === ''
            ? <>
              <h3 className="text-base font-semibold">{tab === 'installed' ? 'No plugins installed' : 'Nothing listed'}</h3>
              <p className="text-xs text-muted-foreground">{tab === 'installed' ? `Nothing is installed in ${name} yet.` : `${name} lists no ${tab === 'skills' ? 'skills' : tab === 'mcp' ? 'MCP servers' : 'extensions'}.`}</p>
            </>
            : <>
              <h3 className="text-base font-semibold">No matching extensions</h3>
              <p className="text-xs text-muted-foreground">No extensions match <span dir="auto" className="font-medium">{q.trim()}</span>.</p>
              <Button type="button" variant="outline" size="sm" className="mt-2" onClick={onClear}>Clear search</Button>
            </>}
        </div>
      ) : (
        <ul className="mt-1 grid grid-cols-1 gap-x-6 @xl:grid-cols-2">
          {listed.map(item => (
            <li key={item.key} className="flex min-w-0 items-center gap-1.5 border-b border-border py-2 @xl:py-[11px]">
              <ItemRow item={item} onOpen={onOpen} detail={scope !== undefined} />
            </li>
          ))}
        </ul>
      )}
      {pages.error !== null && <ErrorLine error={pages.error} />}
      {pages.hasNextPage && (
        <Button type="button" variant="outline" size="sm" className="mt-4" disabled={pages.isFetchingNextPage} onClick={() => { void pages.fetchNextPage() }}>
          {pages.error !== null ? 'Retry loading more' : 'Load more'}
        </Button>
      )}
    </div>
  )
}

const OWNER_LINE: Record<NativeMarketplace['source'], (maker: string) => string> = {
  official: maker => `From ${maker}`,
  directory: maker => `Listed by ${maker} · built by others`,
  local: () => 'Not from Anthropic',
}

/** The marketplaces as Core names them: each official or directory one a section of its first rows, the local ones a card each. Every total is Core's. */
function Sections({ cli, name, marketplaces, onOpen, onShowAll }: {
  cli: NativeCli; name: string; marketplaces: NativeMarketplace[]
  onOpen: (key: string) => void; onShowAll: (listing: NativeListing) => void
}) {
  const maker = cli === 'codex' ? 'OpenAI' : 'Anthropic'
  const local = marketplaces.filter(market => market.source === 'local')
  return (
    <>
      {marketplaces.filter(market => market.source !== 'local').map(market => (
        <Section key={market.name} cli={cli} name={name} maker={maker} market={market} onOpen={onOpen} onShowAll={onShowAll} />
      ))}
      {local.length > 0 && (
        <section aria-labelledby="local-marketplaces" className="mt-[30px]">
          <p className="text-[11px] font-semibold tracking-[0.6px] text-faint-foreground uppercase">Not from {maker}</p>
          <h2 id="local-marketplaces" className="mt-1.5 mb-0.5 text-base font-semibold">On this computer</h2>
          <p className="mb-3 text-xs text-muted-foreground">Marketplaces you added with {name}</p>
          <ul className="grid grid-cols-1 gap-3.5 @xl:grid-cols-2 @3xl:grid-cols-3">
            {local.map(market => (
              <li key={market.name} className="min-w-0">
                <button
                  type="button"
                  onClick={() => onShowAll({ marketplace: market.name })}
                  className="flex w-full min-w-0 items-center gap-3 rounded-xl border border-border bg-card p-3 text-left outline-none hover:bg-muted/40 focus-visible:ring-3 focus-visible:ring-ring/50 pointer-coarse:min-h-11"
                >
                  <span aria-hidden className="flex size-10 shrink-0 items-center justify-center rounded-[11px] border border-border text-muted-foreground"><Laptop className="size-[18px]" /></span>
                  <b dir="auto" className="min-w-0 flex-1 text-sm font-semibold break-words">{market.name}</b>
                  <span className="shrink-0 text-xs text-faint-foreground">{market.installed} installed</span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  )
}

function Section({ cli, name, maker, market, onOpen, onShowAll }: {
  cli: NativeCli; name: string; maker: string; market: NativeMarketplace
  onOpen: (key: string) => void; onShowAll: (listing: NativeListing) => void
}) {
  const ranked = market.source === 'official'
  const listing: NativeListing = ranked ? { marketplace: market.name, order: 'installs' } : { marketplace: market.name }
  const rows = useQuery(nativeSectionQuery(cli, listing))
  const total = market.available.toLocaleString('en-US')
  const items = rows.data?.items.slice(0, SECTION_ROWS)
  return (
    <section aria-labelledby={`section-${market.name}`} className="mt-[30px] first:mt-0">
      <div className="mb-3 flex items-end justify-between gap-3">
        <div className="min-w-0">
          <p className={cn('text-[11px] font-semibold tracking-[0.6px] uppercase', ranked ? 'text-accent-line' : 'text-faint-foreground')}>{OWNER_LINE[market.source](maker)}</p>
          <h2 id={`section-${market.name}`} className="mt-1.5 text-base font-semibold">{ranked ? 'Most installed' : 'Plugin directory'}</h2>
          <p dir="auto" className="mt-0.5 text-xs text-muted-foreground break-words">
            {market.name} · {total} plugins · {ranked ? `ordered by installs ${name} reports` : `A–Z, ${name} reports no ranking here`}
          </p>
        </div>
        <Button type="button" variant="ghost" size="sm" className="shrink-0 font-semibold text-accent-line" onClick={() => onShowAll(listing)}>
          Show all {total}
          <ArrowRight aria-hidden />
        </Button>
      </div>
      {rows.isPending ? (
        <div role="status" aria-label={`Loading ${market.name}…`} aria-busy="true" className="grid grid-cols-1 gap-x-6 @xl:grid-cols-2">
          {Array.from({ length: 4 }, (_, index) => (
            <div key={index} className="flex items-center gap-2 border-b border-border px-[3px] py-[13px]">
              <Skeleton className="size-[39px] shrink-0 rounded-xl" />
              <div className="min-w-0 flex-1 space-y-2"><Skeleton className="h-3 w-2/5" /><Skeleton className="h-2.5 w-4/5" /></div>
            </div>
          ))}
        </div>
      ) : rows.error !== null && items === undefined ? (
        <div className="space-y-2">
          <ErrorLine error={rows.error} />
          <Button type="button" variant="outline" size="sm" onClick={() => { void rows.refetch() }}>Retry</Button>
        </div>
      ) : (
        <ul className="grid grid-cols-1 gap-x-6 @xl:grid-cols-2">
          {items?.map(item => (
            <li key={item.key} className="flex min-w-0 items-center gap-1.5 border-b border-border py-2 @xl:py-[11px]">
              <ItemRow item={item} onOpen={onOpen} detail />
            </li>
          ))}
        </ul>
      )}
    </section>
  )
}

/** The catalog's own shape while Core reads it: the heading row, then divider rows of pictogram and two lines. */
function CatalogSkeleton({ label }: { label: string }) {
  return (
    <div role="status" aria-label={label} aria-busy="true" className="@container w-full min-w-0">
      <span className="sr-only">{label}</span>
      <div aria-hidden="true">
        <div className="flex h-7 items-center justify-between">
          <Skeleton className="h-4 w-28" />
          <Skeleton className="size-7 rounded-lg" />
        </div>
        <div className="mt-1 grid grid-cols-1 gap-x-6 @xl:grid-cols-2">
          {['w-2/5', 'w-1/2', 'w-1/3', 'w-2/5', 'w-1/2', 'w-1/3', 'w-2/5', 'w-1/2'].map((width, index) => (
            <div key={index} className="flex min-w-0 items-center gap-2 border-b border-border px-[3px] py-[13px] @xl:py-[16px] @3xl:gap-[11px]">
              <Skeleton className="size-[39px] shrink-0 rounded-xl" />
              <div className="min-w-0 flex-1 space-y-2">
                <Skeleton className={cn('h-3', width)} />
                <Skeleton className="h-2.5 w-4/5" />
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  )
}

/** The one item Core names as featured. Shown only when Core names one that is in the list. */
function Featured({ item, onOpen }: { item: NativeItem; onOpen: (key: string) => void }) {
  return (
    <section
      aria-label="Featured"
      className="relative isolate mb-5 overflow-hidden rounded-2xl px-4 py-4 text-white shadow-[inset_0_0_0_1px_color-mix(in_srgb,var(--palette-accent-line)_30%,transparent)] @md:px-[22px] @md:py-5 bg-[radial-gradient(ellipse_at_82%_109%,color-mix(in_srgb,var(--palette-accent-line)_55%,transparent)_0,transparent_56%),linear-gradient(110deg,color-mix(in_srgb,var(--palette-accent)_22%,#0d0820)_5%,color-mix(in_srgb,var(--palette-accent)_45%,#0d0820)_65%,color-mix(in_srgb,var(--palette-accent)_55%,#0d0820))]"
    >
      <div aria-hidden className="absolute inset-0 -z-20 bg-[radial-gradient(color-mix(in_srgb,var(--palette-accent-line)_35%,transparent)_0.9px,transparent_1px)] bg-size-[15px_15px] mask-[linear-gradient(90deg,transparent_24%,black_95%)]" />
      <div aria-hidden className="absolute top-[45%] right-[14%] -z-10 scale-[.6] @md:right-[17%] @md:scale-100">
        {[34, 10, -14].map((lift, index) => (
          <span
            key={lift}
            style={{ transform: `translateY(${lift}px) scaleY(.68) rotate(45deg)` }}
            className={cn(
              'absolute -inset-[47px] grid size-[94px] place-items-center rounded-[22px] border border-[color-mix(in_srgb,var(--palette-accent-line)_45%,white)]',
              index < 2
                ? 'bg-[linear-gradient(135deg,color-mix(in_srgb,var(--palette-accent-line)_55%,transparent),color-mix(in_srgb,var(--palette-accent)_60%,transparent))]'
                : 'bg-[linear-gradient(140deg,color-mix(in_srgb,var(--palette-accent-line)_35%,white),var(--palette-accent-line)_52%,var(--palette-accent))] shadow-[5px_6px_0_var(--palette-accent),0_0_36px_color-mix(in_srgb,var(--palette-accent-line)_55%,transparent)]',
            )}
          >
            {index === 2 && <Zap className="size-[45px] -rotate-45 scale-y-125 fill-white text-white" strokeWidth={1.3} />}
          </span>
        ))}
      </div>
      <p className="flex items-center gap-1.5 text-[10.5px] font-semibold tracking-[1.5px] text-white/75 uppercase">
        <Sparkles aria-hidden className="size-3.5" />
        Featured {item.kind === 'mcp' ? 'MCP server' : item.kind}
      </p>
      <h2 dir="auto" className="mt-1 mb-0.5 text-xl font-semibold tracking-[-0.5px] break-words @md:text-[23px]">{item.name}</h2>
      <p dir="auto" className="max-w-[72%] text-xs text-white/85 @md:max-w-[64%] @md:text-[13px]">{item.description}</p>
      <button
        type="button"
        data-row-key={item.key}
        onClick={() => onOpen(item.key)}
        className="mt-4 inline-flex items-center gap-2 rounded-lg bg-[#f4efff] px-3 py-[7px] text-xs font-semibold text-[#2b154f] outline-none hover:bg-[#ded0ff] focus-visible:ring-3 focus-visible:ring-white/60"
      >
        {item.installed ? 'Manage' : 'View'} {item.kind === 'mcp' ? 'MCP server' : item.kind}
        <ArrowUpRight aria-hidden className="size-4" />
      </button>
    </section>
  )
}

/** Provider copy is text only: no markup, no remote image. The name opens the extension; the side action opens the same review. */
const INSTALLS = new Intl.NumberFormat('en-US', { notation: 'compact', maximumFractionDigits: 1 })

/** What Core knows of an item's reach or maker, as it gave it: an install count and a GitHub publisher. */
function reachLine(item: NativeItem): string | null {
  const parts = [
    item.install_count == null ? null : `${INSTALLS.format(item.install_count)} ${item.install_count === 1 ? 'install' : 'installs'}`,
    item.publisher == null ? null : `github · ${item.publisher}`,
  ].filter(part => part !== null)
  return parts.length === 0 ? null : parts.join(' · ')
}

export function ItemRow({ item, onOpen, detail = false }: { item: NativeItem; onOpen: (key: string) => void; detail?: boolean }) {
  const reach = detail ? reachLine(item) : null
  const action = item.installed ? `Manage ${item.name}` : item.kind === 'plugin' ? `Review installation of ${item.name}` : undefined
  return (
    <>
      <button
        type="button"
        data-row-key={item.key}
        onClick={() => onOpen(item.key)}
        className="flex min-w-0 flex-1 items-center gap-2 rounded-lg px-[3px] py-[5px] text-left outline-none hover:bg-muted/40 focus-visible:ring-3 focus-visible:ring-ring/50 @3xl:gap-[11px]"
      >
        <ItemPicture kind={item.kind} />
        <span className="flex min-w-0 flex-col gap-0.5 break-words">
          <span dir="auto" className="text-[13px] font-semibold">{item.name}</span>
          <span dir="auto" className="line-clamp-2 text-xs text-muted-foreground">{item.description}</span>
          {reach !== null && <span dir="auto" className="truncate text-[11.5px] text-faint-foreground">{reach}</span>}
        </span>
      </button>
      {action !== undefined && (
        <button
          type="button"
          aria-label={action}
          onClick={() => onOpen(item.key)}
          className={cn(
            'flex size-[31px] shrink-0 items-center justify-center rounded-lg border outline-none focus-visible:ring-3 focus-visible:ring-ring/50 pointer-coarse:size-11',
            item.installed ? 'border-transparent text-success hover:bg-muted/40' : 'border-border bg-card text-muted-foreground hover:bg-accent hover:text-foreground',
          )}
        >
          {item.installed ? <CircleCheck aria-hidden className="size-4" /> : <Plus aria-hidden className="size-4" />}
        </button>
      )}
    </>
  )
}
