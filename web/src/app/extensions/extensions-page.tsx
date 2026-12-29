import { tr, word } from '@/i18n'
import { getRouteApi, useNavigate, useRouter } from '@tanstack/react-router'
import { cn } from 'cn'
import { ArrowLeft, Asterisk, SquareTerminal } from 'lucide-react'
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { type NativeCli, type NativeListing, type NativeTab, nativePages } from '@/api/native-extensions'
import { CatalogSearch } from './catalog-search'
import { ExtensionDetail } from './extension-detail'
import { Marketplace } from './marketplace'
import { projectsQuery } from '@/api/projects'
import { conversationRolesQuery } from '@/api/conversation-roles'
import { Button } from '@/components/ui/button'
import { useInfiniteQuery, useQuery } from '@tanstack/react-query'

const route = getRouteApi('/extensions')

const CLI_NAMES: Record<NativeCli, string> = { 'claude-code': 'Claude Code', codex: 'Codex' }
const CLIS: { id: NativeCli; Icon: typeof Asterisk; tone: string }[] = [
  { id: 'codex', Icon: SquareTerminal, tone: 'text-accent-line' },
  { id: 'claude-code', Icon: Asterisk, tone: 'text-warning' },
]
const PREVIOUS = tr('extensions.previousExtension')
const TABS: { id: NativeTab; label: string; search: string }[] = [
  { id: 'marketplace', label: tr('extensions.marketplace'), search: word('marketplace') },
  { id: 'installed', label: tr('extensions.installed2'), search: word('plugins') },
  { id: 'skills', label: tr('extensions.skills'), search: word('skills') },
  { id: 'mcp', label: tr('extensions.mcpServers'), search: tr('extensions.mcpServers') },
]
const searchHint = (cli: keyof typeof CLI_NAMES, tab: NativeTab) => tr('extensions.search', { CLI_NAMES: CLI_NAMES[cli], search: TABS.find(entry => entry.id === tab)?.search })

export function ExtensionsPage() {
  const { cli = 'claude-code', tab, q = '', item, marketplace, order, project, profile, agent_role, origin } = route.useSearch()
  const projects = useQuery(projectsQuery)
  const live = !projects.isError && projects.data?.find(p => p.id === project && !p.assistant)
  const navigate = useNavigate({ from: '/extensions' })
  const source = origin && !projects.isError && projects.data?.find(p => p.id === origin.projectId && !p.assistant)
  const roles = useQuery({ ...conversationRolesQuery(origin?.projectId ?? ''), enabled: !!source })
  const available = origin && source && !roles.isError && roles.data?.roles.some(r => r.id === origin.role &&
    r.harnesses.some(h => h.kind === origin.cli && h.available))
  const returnToAgent = origin && available ? () => {
    void navigate({to:'/projects/$projectId/settings', params:{projectId:origin.projectId},
      search:prev => ({settings:prev.settings,agent:prev.agent,section:'agents',agent_role:origin.role,
        cli:origin.cli,panel:origin.panel}),replace:true}).then(() => {
          document.getElementById('agent-access')?.focus()
        })
  } : undefined
  // Agent access leads to the project the person came from or chose; with none, no destination is guessed.
  const agentProject = source || live || undefined
  const agentAccess = returnToAgent ?? (agentProject ? () => {
    void navigate({to:'/projects/$projectId/settings', params:{projectId:agentProject.id},
      search:prev => ({settings:prev.settings,agent:prev.agent,section:'agents',cli})})
  } : undefined)
  const router = useRouter()
  const shownTab: NativeTab = tab ?? 'marketplace'
  const shown = TABS.find(entry => entry.id === shownTab)!
  const tabLabel = shown.label
  // Counted only when Core returned the whole installed list on one page; a partial count is never shown.
  const installed = useInfiniteQuery(nativePages(cli, 'installed', ''))
  const installedFirst = installed.data?.pages[0]
  const installedCount = installedFirst?.status === 'ready' && installedFirst.next == null ? installedFirst.items.length : undefined
  // What Back returns to, one entry per extension opened from another page of this screen.
  const [trail, setTrail] = useState<string[]>([])
  const scroller = useRef<HTMLDivElement>(null)
  const listScroll = useRef(0)
  const returnTo = useRef<string | null>(null)

  const change = useCallback((next: { cli?: NativeCli; tab?: NativeTab; q?: string }) => {
    void navigate({ search: previous => ({ ...previous, ...next, item: undefined,
      // An opened marketplace belongs to one provider's Marketplace tab.
      ...((next.cli && next.cli !== previous.cli) || (next.tab && next.tab !== (previous.tab ?? 'marketplace')) ? { marketplace: undefined, order: undefined } : {}),
      ...(next.cli && next.cli !== previous.cli ? {
        project:next.cli === origin?.cli ? origin?.projectId : undefined, profile:undefined,
        agent_role:next.cli === origin?.cli ? origin?.role : undefined,
      } : {}) }), replace: true })
    setTrail([])
  }, [navigate, origin])
  const setQuery = useCallback((value: string) => change({ q: value.trim() === '' ? undefined : value }), [change])
  // Opening a marketplace is a step of its own, so Back and a reload find it.
  const openMarketplace = useCallback((listing: NativeListing | null) => {
    void navigate({ search: previous => ({ ...previous, item: undefined, marketplace: listing?.marketplace, order: listing?.order === 'installs' ? 'installs' : undefined }) })
  }, [navigate])
  const opened: NativeListing | null = marketplace === undefined ? null : order === undefined ? { marketplace } : { marketplace, order }
  const open = useCallback((key: string) => {
    if (item === undefined) listScroll.current = scroller.current?.scrollTop ?? 0
    setTrail(previous => item === undefined ? [tabLabel] : [...previous, PREVIOUS])
    void navigate({ search: previous => ({ ...previous, item: key }) })
  }, [item, navigate, tabLabel])
  const back = useCallback(() => {
    returnTo.current = item ?? null
    if (trail.length > 0) {
      setTrail(previous => previous.slice(0, -1))
      router.history.back()
    } else {
      void navigate({ search: previous => ({ ...previous, item: undefined }), replace: true })
    }
  }, [item, navigate, router, trail.length])

  // The list stays mounted under a detail, so Back finds its pages, search and scroll where they were left.
  useLayoutEffect(() => {
    if (scroller.current === null) return
    scroller.current.scrollTop = item === undefined ? listScroll.current : 0
  }, [item])
  useEffect(() => {
    if (returnTo.current === null) return
    const key = returnTo.current
    const row = [...document.querySelectorAll<HTMLElement>('[data-row-key]')].find(candidate => candidate.dataset.rowKey === key && candidate.closest('[hidden]') === null)
    row?.focus()
    returnTo.current = null
  }, [item])

  return (
    <div ref={scroller} className="h-full overflow-y-auto">
      <div className="mx-auto max-w-4xl px-3.5 py-[17px] sm:px-[18px] sm:py-[21px] lg:p-[26px]">
        <header className="flex flex-wrap items-center justify-between gap-3">
          <h1 className="text-xl font-semibold tracking-[-0.65px] sm:text-[23px]">{tr('extensions.pluginsSkillsAndMcpServers')}</h1>
          <div role="group" aria-label={tr('extensions.commandLine')} className="inline-flex gap-[3px] rounded-xl border border-border bg-card p-1">
            {CLIS.map(({ id, Icon, tone }) => (
              <button
                key={id}
                type="button"
                aria-pressed={cli === id}
                onClick={() => change({ cli: id })}
                className={cn(
                  'inline-flex items-center gap-[7px] rounded-lg px-2 py-1.5 text-xs font-medium outline-none focus-visible:ring-3 focus-visible:ring-ring/50 sm:px-[11px] pointer-coarse:min-h-11',
                  cli === id ? 'bg-accent text-foreground shadow-sm' : 'text-muted-foreground hover:bg-accent hover:text-foreground',
                )}
              >
                <Icon aria-hidden className={cn('size-4', tone)} />
                {CLI_NAMES[id]}
              </button>
            ))}
          </div>
        </header>
        {origin && !projects.isPending && (!source ? <p role="alert" className="mt-3 text-xs">{tr('extensions.projectUnavailableYouCanStillBrowse')}</p>
          : returnToAgent ? <div className="mt-3 flex flex-wrap items-center gap-x-2 text-xs text-muted-foreground">
            <Button size="sm" variant="ghost" className="-ms-2 text-accent-line" onClick={returnToAgent}>
              <ArrowLeft aria-hidden />
              {tr('extensions.backToAgent')}
            </Button>
            <span><bdi>{source.name}</bdi> / {origin.role === 'planner' ? tr('extensions.planner') : tr('extensions.uiUxDesigner')} · {CLI_NAMES[origin.cli]}</span>
          </div> : !roles.isPending && <p role="alert" className="mt-3 text-xs">{tr('extensions.agentUnavailableChooseANewDestination')}</p>)}
        <div hidden={item !== undefined}>
        <div role="tablist" aria-label={tr('extensions.catalog')} className="mt-[11px] mb-[18px] flex flex-wrap justify-between gap-x-2 border-b border-border sm:justify-start sm:gap-x-[22px]">
          {TABS.map(({ id, label }, index) => (
            <button
              key={id}
              type="button"
              role="tab"
              id={`extensions-tab-${id}`}
              aria-selected={shownTab === id}
              aria-controls="extensions-panel"
              tabIndex={shownTab === id ? 0 : -1}
              onClick={() => change({ tab: id })}
              onKeyDown={event => {
                if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') return
                event.preventDefault()
                const next = TABS[(index + (event.key === 'ArrowRight' ? 1 : TABS.length - 1)) % TABS.length]!
                change({ tab: next.id })
                document.getElementById(`extensions-tab-${next.id}`)?.focus()
              }}
              className={cn(
                '-mb-px inline-flex items-center gap-1.5 border-b-2 py-3 text-xs font-medium outline-none focus-visible:ring-3 focus-visible:ring-ring/50 sm:text-[13px]',
                shownTab === id ? 'border-accent-line text-accent-line' : 'border-transparent text-muted-foreground hover:text-foreground',
              )}
            >
              {label}
              {id === 'installed' && installedCount !== undefined && (
                <span className="hidden rounded-[7px] border border-border bg-card px-1.5 text-[11px] leading-[1.7] sm:inline">{installedCount}</span>
              )}
            </button>
          ))}
        </div>
        <div role="tabpanel" id="extensions-panel" aria-labelledby={`extensions-tab-${shownTab}`} className="space-y-4">
          <CatalogSearch value={q} label={tr('extensions.searchExtensions', { CLI_NAMES: CLI_NAMES[cli] })} placeholder={searchHint(cli, shownTab)} onChange={setQuery} />
          {/* A provider or search change is a new query key, so another provider's late answer lands in its own cache. */}
          <Marketplace key={`${cli}:${shownTab}`} cli={cli} name={CLI_NAMES[cli]} tab={shownTab} q={q} opened={opened} onOpenMarketplace={openMarketplace} onClear={() => setQuery('')} onOpen={open} onAgentAccess={agentAccess} />
        </div>
        </div>
        {item !== undefined &&
          <ExtensionDetail key={`${cli}:${item}:${project}:${profile}:${agent_role}`} cli={cli} item={item}
            target={live && (!agent_role || !origin || (available && origin.cli === cli && origin.role === agent_role && origin.projectId === live.id))
              ? { projectId: live.id, projectName: live.name, profile, role:agent_role } : undefined}
            returnToAgent={agent_role && origin?.cli === cli ? returnToAgent : undefined}
            backLabel={trail.at(-1) ?? tabLabel} onBack={back} onOpen={open}
            chooser={<>
              <label className="flex flex-wrap items-center gap-3 text-xs text-muted-foreground">{tr('extensions.project')}
                <select aria-label={tr('extensions.projectForAgentAccess')} value={live ? live.id : ''}
                  className="min-w-0 max-w-full rounded-lg border border-border bg-card px-3 py-2 text-xs"
                  onChange={event => {
                    const id = event.target.value
                    void navigate({ search: prev => ({ ...prev, project:id || undefined, agent_role:undefined, profile:undefined }), replace:true })
                  }}>
                  <option value="">{tr('extensions.chooseProject')}</option>
                  {projects.data?.filter(p => !p.assistant).map(p => <option value={p.id} key={p.id}>{p.name} · {p.id.slice(0,8)}</option>)}
                </select>
              </label>
              {project && !live && !projects.isPending && <p role="alert" className="text-xs">{tr('extensions.projectUnavailableChooseAProjectToManage')}</p>}
            </>} />}
      </div>
    </div>
  )
}
