// One job: the MCP servers and plugins this project's agents are given, with what Core knows of their state.
import { tr } from '@/i18n'
import { useInfiniteQuery, useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { Blocks, Plug } from 'lucide-react'
import { cn } from 'cn'
import { addOnsQuery } from '@/api/add-ons'
import { designerExtensionsQuery, projectExtensionsQuery } from '@/api/extensions'
import { nativePages } from '@/api/native-extensions'
import type { Project } from '@/api/projects'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../../error-line'
import { type Folds, Quiet, quietLink, Rows, Section } from './section'

interface Connector {
  readonly key: string
  readonly name: string
  readonly kind: 'MCP server' | 'Plugin'
  /** Who gets it, or where it comes from. */
  readonly from: string
  readonly state?: { readonly label: string; readonly wrong?: boolean }
}

const ROLES: Record<string, string> = { planner: tr('panels.planner'), designer: tr('panels.designer'), executor: tr('panels.executors'), aylul: 'AYLUL' }

export function ConnectorsSection({ project, folds }: { project: Project; folds: Folds }) {
  const addOns = useQuery(addOnsQuery(project.id))
  const planner = useQuery(projectExtensionsQuery(project.id))
  const designer = useQuery(designerExtensionsQuery(project.id))
  // Agents with their CLI's whole setup also get what the person installed in it.
  const own = project.agent_tools === 'full'
  const claude = useInfiniteQuery({ ...nativePages('claude-code', 'installed', ''), enabled: own })
  const claudeMcp = useInfiniteQuery({ ...nativePages('claude-code', 'mcp', ''), enabled: own })
  const codex = useInfiniteQuery({ ...nativePages('codex', 'installed', ''), enabled: own })
  const codexMcp = useInfiniteQuery({ ...nativePages('codex', 'mcp', ''), enabled: own })

  const found = new Map<string, Connector>()
  for (const addOn of addOns.data?.add_ons ?? []) {
    if (addOn.roles.length === 0) continue
    found.set(`add-on:${addOn.id}`, {
      key: addOn.id, name: addOn.name, kind: 'MCP server', from: addOn.roles.map(role => ROLES[role] ?? role).join(', '),
      state: addOn.missing.length > 0 ? { label: tr('panels.needs', { map: addOn.missing.map(one => one.program).join(', ') }), wrong: true } : { label: tr('panels.on') },
    })
  }
  const library = (role: string, items: readonly { id: string; name: string; enabled: boolean }[] | undefined, kind: Connector['kind']) => {
    for (const item of items ?? []) {
      if (!item.enabled) continue
      const key = `library:${item.id}`
      const had = found.get(key)
      found.set(key, { key, name: item.name, kind, from: had ? `${had.from}, ${role}` : role, state: { label: tr('panels.on') } })
    }
  }
  library(tr('panels.planner'), planner.data?.mcp, 'MCP server')
  library('Planner', planner.data?.plugins, 'Plugin')
  library(tr('panels.designer'), designer.data?.mcp, 'MCP server')
  for (const [label, query] of [['Claude Code', claude], ['Claude Code', claudeMcp], ['Codex', codex], ['Codex', codexMcp]] as const) {
    for (const item of query.data?.pages[0]?.items ?? []) {
      // A CLI's built-in parts are not something the person connected.
      if (!item.installed || item.kind === 'skill' || item.marketplace === 'builtin') continue
      found.set(`cli:${label}:${item.key}`, {
        key: `${label}:${item.key}`, name: item.name, kind: item.kind === 'mcp' ? 'MCP server' : 'Plugin', from: `Your ${label}`,
        state: item.availability === 'setup_required' ? { label: tr('panels.needsSetup'), wrong: true } : item.availability === 'ready' ? { label: tr('panels.ready') } : undefined,
      })
    }
  }
  const connectors = [...found.values()]
  const pending = addOns.isPending || planner.isPending || designer.isPending
  const error = addOns.error ?? planner.error ?? designer.error
  const wrong = connectors.filter(one => one.state?.wrong).length
  return (
    <Section id="connectors" title={tr('panels.connectors')} icon={Plug} folds={folds} holds={connectors.length > 0}
      summary={wrong > 0 ? <span className="text-warning">{tr('panels.needSetup', { wrong })}</span> : connectors.length > 0 ? connectors.length : pending ? undefined : tr('panels.none')}>
      {pending && <SkeletonContent label={tr('panels.readingConnectors')} className="p-3" />}
      {error !== null && <div className="p-3"><ErrorLine error={error} /></div>}
      <Rows>
        {connectors.map(one => (
          <li key={one.key} className="flex items-center gap-2.5 px-3 py-2">
            <Blocks aria-hidden className="size-4 shrink-0 text-muted-foreground" />
            <span className="min-w-0 flex-1">
              <bdi className="block truncate text-[13px] font-medium">{one.name}</bdi>
              <span className="block truncate text-xs text-muted-foreground">{one.kind} · {one.from}</span>
            </span>
            {one.state && <span className={cn('shrink-0 text-xs', one.state.wrong ? 'text-warning' : 'text-success')}>{one.state.label}</span>}
          </li>
        ))}
      </Rows>
      {!pending && <Quiet>
        {connectors.length === 0 && `${tr('panels.noConnector')} `}
        <Link to="/extensions/add-ons" search={{ project: project.id }} className={quietLink}>{connectors.length === 0 ? tr('panels.addOne') : tr('panels.manageAddOns')}</Link>
      </Quiet>}
    </Section>
  )
}
