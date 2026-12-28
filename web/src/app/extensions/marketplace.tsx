import { Rich, formatNumber, said, tr, word } from '@/i18n'
import { useInfiniteQuery, useQuery, useQueryClient } from '@tanstack/react-query'
import { ArrowLeft, ArrowRight, ArrowUpRight, CircleCheck, Globe, Laptop, Package, Plus, RefreshCw, Server, ShieldCheck, Sparkles, Zap } from 'lucide-react'
import type { CSSProperties, ReactNode } from 'react'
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
  unavailable: cli => tr('extensions.isNotAvailableOnThisComputer', { cli }),
  timeout: cli => tr('extensions.didNotAnswerInTime', { cli }),
  unsupported: cli => tr('extensions.thisVersionOfCannotListExtensions', { cli }),
  setup_required: cli => tr('extensions.needsSetupBeforeItCanListExtensions', { cli }),
  invalid_output: cli => tr('extensions.gaveAListShadowsCouldNotRead', { cli }),
}

const HEADING: Record<NativeTab, string> = { marketplace: tr('extensions.allExtensions'), installed: tr('extensions.installedPlugins'), skills: tr('extensions.skills'), mcp: tr('extensions.mcpServers') }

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

export function Marketplace({ cli, name, tab, q, opened, onOpenMarketplace, onClear, onOpen, onAgentAccess }: {
  cli: NativeCli; name: string; tab: NativeTab; q: string
  /** The marketplace opened from the sections, as the URL names it; a search always reads the whole catalog. */
  opened: NativeListing | null; onOpenMarketplace: (listing: NativeListing | null) => void
  onClear: () => void; onOpen: (key: string) => void
  /** Where Agent access leads, when a live project is known; the link is hidden otherwise. */
  onAgentAccess?: () => void
}) {
  const queryClient = useQueryClient()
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
      setRefreshError(error instanceof Error ? error : new Error(tr('extensions.refreshFailed')))
    } finally {
      setRefreshingKey(current => current === listKey ? null : current)
    }
  }

  const loading = <CatalogSkeleton label={tr('extensions.loadingExtensions', { name })} />
  if (pages.isPending) return loading

  if (pages.error !== null && pages.data === undefined) {
    if (pages.isFetching || refreshing) return loading
    const expired = pages.error instanceof ApiError && pages.error.problem.kind === 'daemon' && pages.error.problem.code === 'INVALID_CURSOR'
    return (
      <div className="space-y-3">
        <ErrorLine error={pages.error} />
        <Button type="button" variant="outline" size="sm" disabled={pages.isFetching} onClick={() => { void (expired ? refresh() : pages.refetch()) }}>
          {expired ? tr('extensions.startOver') : tr('extensions.retry')}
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
  const maker = cli === 'codex' ? 'OpenAI' : 'Anthropic'
  // An opened marketplace keeps the title and owner line its section showed.
  const openedMarket = scope === undefined ? undefined : first.marketplaces.find(market => market.name === scope.marketplace)
  const heading = searching ? tr('extensions.searchResults') : scope !== undefined ? (openedMarket === undefined ? scope.marketplace : sectionTitle(openedMarket)) : HEADING[tab]
  // Rows of one name are told apart by what differs: their marketplace's source when they come from
  // different marketplaces, and the scope of an install when one plugin is installed twice.
  const namesakes = new Map<string, NativeItem[]>()
  for (const item of listed) namesakes.set(item.name, [...(namesakes.get(item.name) ?? []), item])
  const tagsOf = (item: NativeItem): string[] => {
    const others = (namesakes.get(item.name) ?? []).filter(other => other !== item)
    const tags: string[] = []
    if (others.some(other => other.marketplace !== item.marketplace)) {
      tags.push(sourceTag(item.marketplace, first.marketplaces.find(market => market.name === item.marketplace)))
    }
    if (item.installed && others.some(other => other.installed && other.marketplace === item.marketplace)) tags.push(SCOPE[item.scope])
    return tags
  }

  if (first.status !== 'ready') {
    if (refreshing) return loading
    return (
      <div className="space-y-3" role="status">
        <p className="text-sm">{STATUS_LINE[first.status](name)}</p>
        {first.reason != null && <p dir="auto" className="text-xs text-muted-foreground">{said(first.reason)}</p>}
        <p className="text-xs text-faint-foreground">{tr('extensions.theOtherCommandLineKeepsWorking')}</p>
        <Button type="button" variant="outline" size="sm" disabled={refreshing} onClick={() => { void refresh() }}>
          {first.status === 'timeout' ? tr('extensions.retry') : tr('extensions.refresh')}
        </Button>
        {refreshError !== null && <ErrorLine error={refreshError} />}
      </div>
    )
  }

  const tools = (
    <div className="flex shrink-0 items-center gap-1">
      <Tooltip>
        <TooltipTrigger render={
          <Button
            type="button"
            variant="ghost"
            size="icon-sm"
            aria-label={tr('extensions.refreshList')}
            aria-busy={spinning}
            className="text-muted-foreground data-disabled:opacity-60 pointer-coarse:size-11"
            disabled={spinning || pages.isFetching}
            focusableWhenDisabled
            onClick={() => { void refresh() }}
          >
            <RefreshCw aria-hidden className={cn(spinning && 'motion-safe:animate-spin')} />
          </Button>
        } />
        <TooltipContent side="bottom">{tr('extensions.refreshList')}</TooltipContent>
      </Tooltip>
      {onAgentAccess !== undefined && (
        <Button type="button" variant="ghost" size="sm" className="text-accent-line" onClick={onAgentAccess}>
          {tr('extensions.agentAccess')}
          <ArrowRight aria-hidden />
        </Button>
      )}
    </div>
  )

  return (
    <div className="@container">
      {featured !== undefined && <Featured item={featured} onOpen={onOpen} />}
      {first.stale && (
        <p role="status" className="mb-3 rounded-lg border border-border px-3 py-2 text-xs text-muted-foreground">
          {tr('extensions.thisIsTheLastListShadowsSaved', { name })}
        </p>
      )}
      {refreshError !== null && <ErrorLine error={refreshError} />}
      {sectioned ? (
        <Sections cli={cli} name={name} maker={maker} marketplaces={first.marketplaces} tools={tools} onOpen={onOpen} onShowAll={onOpenMarketplace} />
      ) : (
        <>
          {scope !== undefined && (
            <Button type="button" variant="ghost" size="sm" className="-ms-2 mb-2 text-accent-line" onClick={() => onOpenMarketplace(null)}>
              <ArrowLeft aria-hidden />
              {tr('extensions.allMarketplaces')}
            </Button>
          )}
          <div className="flex flex-wrap items-end justify-between gap-x-3 gap-y-1">
            <div className="min-w-0">
              {openedMarket !== undefined && <OwnerLine market={openedMarket} maker={maker} />}
              <h2 dir="auto" className="min-w-0 text-base font-semibold tracking-[-0.15px] break-words">{heading}</h2>
              {openedMarket !== undefined && <p dir="auto" className="mt-0.5 text-xs text-muted-foreground break-words">{sectionLine(openedMarket, name)}</p>}
            </div>
            {tools}
          </div>
        </>
      )}
      {sectioned ? null : listed.length === 0 ? (
        <div role="status" className="space-y-2 py-9 text-center">
          {q.trim() === ''
            ? <>
              <h3 className="text-base font-semibold">{tab === 'installed' ? tr('extensions.noPluginsInstalled') : tr('extensions.nothingListed')}</h3>
              <p className="text-xs text-muted-foreground">{tab === 'installed' ? tr('extensions.nothingIsInstalledInYet', { name }) : tab === 'skills' ? tr('extensions.listsNoSkills', { name }) : tab === 'mcp' ? tr('extensions.listsNoMcp', { name }) : tr('extensions.listsNoExtensions', { name })}</p>
            </>
            : <>
              <h3 className="text-base font-semibold">{tr('extensions.noMatchingExtensions')}</h3>
              <p className="text-xs text-muted-foreground"><Rich text="extensions.noExtensionsMatch" values={{ q: q.trim() }} parts={{ span: <span dir="auto" className="font-medium" /> }} /></p>
              <Button type="button" variant="outline" size="sm" className="mt-2" onClick={onClear}>{tr('extensions.clearSearch')}</Button>
            </>}
        </div>
      ) : (
        <ul className="mt-1 grid grid-cols-1 gap-x-6 @xl:grid-cols-2">
          {listed.map(item => (
            <li key={item.key} className="flex min-w-0 items-center gap-1.5 border-b border-border py-2 @xl:py-[11px]">
              <ItemRow item={item} onOpen={onOpen} detail={scope !== undefined || searching} tags={tagsOf(item)} />
            </li>
          ))}
        </ul>
      )}
      {pages.error !== null && <ErrorLine error={pages.error} />}
      {/* The sections read their own first rows; only a single list pages on. */}
      {!sectioned && pages.hasNextPage && (
        <Button type="button" variant="outline" size="sm" className="mt-4" disabled={pages.isFetchingNextPage} onClick={() => { void pages.fetchNextPage() }}>
          {pages.error !== null ? tr('extensions.retryLoadingMore') : tr('extensions.loadMore')}
        </Button>
      )}
    </div>
  )
}

const SCOPE: Record<NativeItem['scope'], string> = { user: tr('extensions.user'), project: tr('extensions.project'), local: tr('extensions.local'), profile: tr('extensions.profile'), unknown: tr('extensions.unknown') }

/** A row's marketplace as its tag: the source Core gives it, or a local (or unlisted) marketplace's own name. */
function sourceTag(name: string, market: NativeMarketplace | undefined): string {
  return market?.source === 'official' ? tr('extensions.official') : market?.source === 'directory' ? tr('extensions.directory') : name
}

const OWNER: Record<NativeMarketplace['source'], { Icon: typeof Package; line: (maker: string) => string }> = {
  official: { Icon: ShieldCheck, line: maker => tr('extensions.from', { maker }) },
  directory: { Icon: Globe, line: maker => tr('extensions.listedByBuiltByOthers', { maker }) },
  local: { Icon: Laptop, line: maker => tr('extensions.notFrom', { maker }) },
  builtin: { Icon: Package, line: maker => tr('extensions.builtInBy', { maker }) },
}

/** Who stands behind a marketplace, with its pictogram: the maker's own, listed by the maker, or added on this computer. */
function OwnerLine({ market, maker }: { market: Pick<NativeMarketplace, 'source'>; maker: string }) {
  const { Icon, line } = OWNER[market.source]
  return (
    <p className={cn('mb-1.5 flex items-center gap-1.5 text-[11px] font-semibold tracking-[0.6px] uppercase', market.source === 'official' ? 'text-accent-line' : 'text-faint-foreground')}>
      <Icon aria-hidden className="size-3.5 shrink-0" strokeWidth={1.9} />
      {line(maker)}
    </p>
  )
}

/** A marketplace's title: what its section is, or a local one's own name. */
function sectionTitle(market: NativeMarketplace): string {
  return market.source === 'official' ? tr('extensions.mostInstalled') : market.source === 'directory' ? tr('extensions.pluginDirectory') : market.name
}

/** Its name, Core's total, and the order Core reads it in. */
function sectionLine(market: NativeMarketplace, name: string): string {
  const total = tr('extensions.pluginsTotal', { total: formatNumber(market.available) })
  if (market.source === 'official') return tr('extensions.orderedByInstallsReports', { market: market.name, total, name })
  if (market.source === 'directory') return tr('extensions.aZReportsNoRankingHere', { market: market.name, total, name })
  return `${total} · A–Z`
}

/** The marketplaces as Core names them: each official or directory one a section of its first rows, the local ones a card each. Every total is Core's. The tools sit on the first heading row. */
function Sections({ cli, name, maker, marketplaces, tools, onOpen, onShowAll }: {
  cli: NativeCli; name: string; maker: string; marketplaces: NativeMarketplace[]; tools: ReactNode
  onOpen: (key: string) => void; onShowAll: (listing: NativeListing) => void
}) {
  const ranked = marketplaces.filter(market => market.source === 'official' || market.source === 'directory')
  const local = marketplaces.filter(market => market.source === 'local')
  return (
    <>
      {ranked.map((market, index) => (
        <Section key={market.name} cli={cli} name={name} maker={maker} market={market} tools={index === 0 ? tools : undefined} onOpen={onOpen} onShowAll={onShowAll} />
      ))}
      {local.length > 0 && (
        <section aria-labelledby="local-marketplaces" className="mt-[30px] first:mt-0">
          <div className="mb-3 flex items-start justify-between gap-3">
            <div className="min-w-0">
              <OwnerLine market={{ source: 'local' }} maker={maker} />
              <h2 id="local-marketplaces" className="mb-0.5 text-base font-semibold">{tr('extensions.onThisComputer')}</h2>
              <p className="text-xs text-muted-foreground">{tr('extensions.marketplacesYouAddedWith', { name })}</p>
            </div>
            {ranked.length === 0 && tools}
          </div>
          <ul className="grid grid-cols-1 gap-3.5 @xl:grid-cols-2 @3xl:grid-cols-3">
            {local.map(market => (
              <li key={market.name} className="min-w-0">
                <button
                  type="button"
                  onClick={() => onShowAll({ marketplace: market.name })}
                  className="flex w-full min-w-0 items-center gap-3 rounded-xl border border-border bg-card p-3 text-lead outline-none hover:bg-muted/40 focus-visible:ring-3 focus-visible:ring-ring/50 pointer-coarse:min-h-11"
                >
                  <span aria-hidden className="flex size-10 shrink-0 items-center justify-center rounded-[11px] border border-border text-muted-foreground"><Laptop className="size-[18px]" /></span>
                  <b dir="auto" className="min-w-0 flex-1 text-sm font-semibold break-words">{market.name}</b>
                  <span className="shrink-0 text-xs text-faint-foreground">{tr('extensions.installed', { installed: market.installed })}</span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  )
}

function Section({ cli, name, maker, market, tools, onOpen, onShowAll }: {
  cli: NativeCli; name: string; maker: string; market: NativeMarketplace; tools?: ReactNode
  onOpen: (key: string) => void; onShowAll: (listing: NativeListing) => void
}) {
  const ranked = market.source === 'official'
  const listing: NativeListing = ranked ? { marketplace: market.name, order: 'installs' } : { marketplace: market.name }
  const rows = useQuery(nativeSectionQuery(cli, listing))
  const total = formatNumber(market.available)
  const items = rows.data?.items.slice(0, SECTION_ROWS)
  return (
    <section aria-labelledby={`section-${market.name}`} className="mt-[30px] first:mt-0">
      <div className="mb-3 flex items-end justify-between gap-3">
        <div className="min-w-0">
          <OwnerLine market={market} maker={maker} />
          <h2 id={`section-${market.name}`} className="text-base font-semibold">{sectionTitle(market)}</h2>
          <p dir="auto" className="mt-0.5 text-xs text-muted-foreground break-words">{sectionLine(market, name)}</p>
        </div>
        <div className="flex shrink-0 flex-col items-end justify-between gap-1 self-stretch">
          {tools}
          <Button type="button" variant="ghost" size="sm" className="font-semibold text-accent-line" onClick={() => onShowAll(listing)}>
            {tr('extensions.showAll', { total })}
            <ArrowRight aria-hidden />
          </Button>
        </div>
      </div>
      {rows.isPending ? (
        <div role="status" aria-label={tr('extensions.loading', { market: market.name })} aria-busy="true" className="grid grid-cols-1 gap-x-6 @xl:grid-cols-2">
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
          <Button type="button" variant="outline" size="sm" onClick={() => { void rows.refetch() }}>{tr('extensions.retry')}</Button>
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
      aria-label={tr('extensions.featured')}
      className="relative isolate mb-5 overflow-hidden rounded-2xl px-4 py-4 text-white shadow-[inset_0_0_0_1px_color-mix(in_srgb,var(--palette-accent-line)_30%,transparent)] @md:px-[22px] @md:py-5 bg-[radial-gradient(ellipse_at_82%_109%,color-mix(in_srgb,var(--palette-accent-line)_55%,transparent)_0,transparent_56%),linear-gradient(110deg,color-mix(in_srgb,var(--palette-accent)_22%,#0d0820)_5%,color-mix(in_srgb,var(--palette-accent)_45%,#0d0820)_65%,color-mix(in_srgb,var(--palette-accent)_55%,#0d0820))]"
    >
      <div aria-hidden className="absolute inset-0 -z-20 bg-[radial-gradient(color-mix(in_srgb,var(--palette-accent-line)_35%,transparent)_0.9px,transparent_1px)] bg-size-[15px_15px] mask-[linear-gradient(90deg,transparent_24%,black_95%)]" />
      <div aria-hidden className="absolute top-[45%] end-[14%] -z-10 scale-[.6] @md:end-[17%] @md:scale-100">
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
        {item.kind === 'mcp' ? tr('extensions.featuredMcp') : item.kind === 'skill' ? tr('extensions.featuredSkill') : tr('extensions.featuredPlugin')}
      </p>
      <h2 dir="auto" className="mt-1 mb-0.5 text-xl font-semibold tracking-[-0.5px] break-words @md:text-[23px]">{item.name}</h2>
      <p dir="auto" className="max-w-[72%] text-xs text-white/85 @md:max-w-[64%] @md:text-[13px]">{item.description}</p>
      <button
        type="button"
        data-row-key={item.key}
        onClick={() => onOpen(item.key)}
        className="mt-4 inline-flex items-center gap-2 rounded-lg bg-[#f4efff] px-3 py-[7px] text-xs font-semibold text-[#2b154f] outline-none hover:bg-[#ded0ff] focus-visible:ring-3 focus-visible:ring-white/60"
      >
        {item.installed ? tr('extensions.manage') : tr('extensions.view')} {item.kind === 'mcp' ? tr('extensions.mcpServer') : word(item.kind)}
        <ArrowUpRight aria-hidden className="size-4" />
      </button>
    </section>
  )
}

/** Provider copy is text only: no markup, no remote image. The name opens the extension; the side action opens the same review. */

/** What Core knows of an item's reach or maker, as it gave it: an install count and a GitHub publisher. */
function reachLine(item: NativeItem): string | null {
  const parts = [
    item.install_count == null ? null : tr('extensions.installs', { count: item.install_count, installs: formatNumber(item.install_count, { notation: 'compact', maximumFractionDigits: 1 }) }),
    item.publisher == null ? null : `github · ${item.publisher}`,
  ].filter(part => part !== null)
  return parts.length === 0 ? null : parts.join(' · ')
}

export function ItemRow({ item, onOpen, detail = false, tags = [] }: {
  item: NativeItem; onOpen: (key: string) => void; detail?: boolean
  /** What tells the item apart from another row of its name: its marketplace's source, its install scope. */
  tags?: string[]
}) {
  const reach = detail ? reachLine(item) : null
  const action = item.installed ? tr('extensions.manage2', { item: item.name }) : item.kind === 'plugin' ? tr('extensions.reviewInstallationOf', { item: item.name }) : undefined
  return (
    <>
      <button
        type="button"
        data-row-key={item.key}
        onClick={() => onOpen(item.key)}
        className="flex min-w-0 flex-1 items-center gap-2 rounded-lg px-[3px] py-[5px] text-lead outline-none hover:bg-muted/40 focus-visible:ring-3 focus-visible:ring-ring/50 @3xl:gap-[11px]"
      >
        <ItemPicture kind={item.kind} />
        <span className="flex min-w-0 flex-col gap-0.5 break-words">
          <span className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-0.5">
            <span dir="auto" className="text-[13px] font-semibold">{item.name}</span>
            {tags.map(tag => <span key={tag} dir="auto" className="rounded-[6px] border border-border px-1.5 text-[11px] leading-[1.6] text-muted-foreground">{tag}</span>)}
          </span>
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
