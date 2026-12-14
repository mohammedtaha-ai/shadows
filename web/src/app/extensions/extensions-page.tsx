import { getRouteApi, useNavigate, useRouter } from '@tanstack/react-router'
import { cn } from 'cn'
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { NativeCli, NativeTab } from '@/api/native-extensions'
import { CatalogSearch } from './catalog-search'
import { ExtensionDetail } from './extension-detail'
import { Marketplace } from './marketplace'
import { projectsQuery } from '@/api/projects'
import { conversationRolesQuery } from '@/api/conversation-roles'
import { Button } from '@/components/ui/button'
import { useQuery } from '@tanstack/react-query'

const route = getRouteApi('/extensions')

const CLI_NAMES: Record<NativeCli, string> = { 'claude-code': 'Claude Code', codex: 'Codex' }
const CLIS: NativeCli[] = ['claude-code', 'codex']
const TABS: { id: NativeTab; label: string }[] = [
  { id: 'marketplace', label: 'Marketplace' },
  { id: 'installed', label: 'Installed' },
  { id: 'skills', label: 'Skills' },
  { id: 'mcp', label: 'MCP servers' },
]

export function ExtensionsPage() {
  const { cli = 'claude-code', tab, q = '', item, project, profile, agent_role, origin } = route.useSearch()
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
  const router = useRouter()
  const shownTab: NativeTab = tab ?? 'marketplace'
  const tabLabel = TABS.find(entry => entry.id === shownTab)!.label
  // What Back returns to, one entry per extension opened from another page of this screen.
  const [trail, setTrail] = useState<string[]>([])
  const scroller = useRef<HTMLDivElement>(null)
  const listScroll = useRef(0)
  const returnTo = useRef<string | null>(null)

  const change = useCallback((next: { cli?: NativeCli; tab?: NativeTab; q?: string }) => {
    void navigate({ search: previous => ({ ...previous, ...next, item: undefined,
      ...(next.cli && next.cli !== previous.cli ? {
        project:next.cli === origin?.cli ? origin?.projectId : undefined, profile:undefined,
        agent_role:next.cli === origin?.cli ? origin?.role : undefined,
      } : {}) }), replace: true })
    setTrail([])
  }, [navigate, origin])
  const setQuery = useCallback((value: string) => change({ q: value.trim() === '' ? undefined : value }), [change])
  const open = useCallback((key: string) => {
    if (item === undefined) listScroll.current = scroller.current?.scrollTop ?? 0
    setTrail(previous => item === undefined ? [tabLabel] : [...previous, 'Previous extension'])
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
      <div className="mx-auto max-w-4xl space-y-5 px-6 py-8">
        <header className="space-y-1">
          <h1 className="text-base font-medium">Extensions</h1>
          <p className="text-xs text-faint-foreground">Plugins, skills and MCP servers as {CLI_NAMES[cli]} lists them.</p>
        </header>
        {origin && !projects.isPending && (!source ? <p role="alert">Project unavailable. You can still browse extensions.</p>
          : returnToAgent ? <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
            <span>{source.name} · {origin.role === 'planner' ? 'Planner' : 'UI/UX Designer'} · {CLI_NAMES[origin.cli]}</span>
            <Button size="sm" variant="outline" onClick={returnToAgent}>Back to agent</Button>
          </div> : !roles.isPending && <p role="alert">Agent unavailable. Choose a new destination.</p>)}
        <div role="group" aria-label="Command line" className="flex flex-wrap gap-2">
          {CLIS.map(id => (
            <button
              key={id}
              type="button"
              aria-pressed={cli === id}
              onClick={() => change({ cli: id })}
              className={cn(
                'rounded-md border px-3 py-1 text-xs outline-none focus-visible:ring-3 focus-visible:ring-ring/50',
                cli === id ? 'border-foreground font-medium' : 'border-border text-muted-foreground hover:text-foreground',
              )}
            >
              {CLI_NAMES[id]}
            </button>
          ))}
        </div>
        <div hidden={item !== undefined} className="space-y-5">
        <div role="tablist" aria-label="Catalog" className="flex gap-1 border-b border-border">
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
                '-mb-px border-b-2 px-3 py-2 text-sm outline-none focus-visible:ring-3 focus-visible:ring-ring/50',
                shownTab === id ? 'border-foreground font-medium' : 'border-transparent text-muted-foreground hover:text-foreground',
              )}
            >
              {label}
            </button>
          ))}
        </div>
        <div role="tabpanel" id="extensions-panel" aria-labelledby={`extensions-tab-${shownTab}`} className="space-y-4">
          <CatalogSearch value={q} label={`Search ${CLI_NAMES[cli]} extensions`} onChange={setQuery} />
          {/* A provider or search change is a new query key, so another provider's late answer lands in its own cache. */}
          <Marketplace key={`${cli}:${shownTab}`} cli={cli} name={CLI_NAMES[cli]} tab={shownTab} q={q} onClear={() => setQuery('')} onOpen={open} />
        </div>
        </div>
        {item !== undefined && <>
          <label className="flex flex-wrap items-center gap-3 text-xs">Agent access
            <select aria-label="Project for agent access" value={live ? live.id : ''}
              className="min-w-0 max-w-full rounded-lg border border-border bg-background px-3 py-2 text-sm"
              onChange={event => {
                const id = event.target.value
                void navigate({ search: prev => ({ ...prev, project:id || undefined, agent_role:undefined, profile:undefined }), replace:true })
              }}>
              <option value="">Choose project</option>
              {projects.data?.filter(p => !p.assistant).map(p => <option value={p.id} key={p.id}>{p.name} · {p.id.slice(0,8)}</option>)}
            </select>
          </label>
          {project && !live && !projects.isPending && <p role="alert">Project unavailable. Choose a project to manage access.</p>}
          <ExtensionDetail key={`${cli}:${item}:${project}:${profile}:${agent_role}`} cli={cli} item={item}
            target={live && (!agent_role || !origin || (available && origin.cli === cli && origin.role === agent_role && origin.projectId === live.id))
              ? { projectId: live.id, projectName: live.name, profile, role:agent_role } : undefined}
            returnToAgent={agent_role && origin?.cli === cli ? returnToAgent : undefined}
            backLabel={trail.at(-1) ?? tabLabel} onBack={back} onOpen={open} />
        </>}
      </div>
    </div>
  )
}
