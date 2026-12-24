// One job: the project's tables or screens as a diagram, a list and one opened element.
import { useQuery } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { cn } from 'cn'
import { useMemo } from 'react'
import { Nothing } from '@/app/home/section'
import { elementsQuery } from '@/api/project-state'
import { ErrorLine } from '@/app/error-line'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { screenDiagram, tableDiagram } from './diagram-layout'
import { ElementCanvas } from './element-canvas'
import { ElementPanel } from './element-panel'
import { StateBadge } from './state-badge'

const KINDS = {
  table: { view: 'tables', diagram: tableDiagram, canvas: 'ER diagram', list: 'Tables list', loading: 'Loading tables…', noun: 'table', plural: 'tables' },
  screen: { view: 'screens', diagram: screenDiagram, canvas: 'Screen flow', list: 'Screens list', loading: 'Loading screens…', noun: 'screen', plural: 'screens' },
} as const

export function ElementsView({ kind, projectId, element, revision, removed }: {
  kind: 'table' | 'screen'; projectId: string; element?: string; revision?: number; removed: boolean
}) {
  const config = KINDS[kind]
  const elements = useQuery(elementsQuery(projectId))
  const navigate = useNavigate()
  const all = elements.data
  const ofKind = useMemo(() => (all ?? []).filter(view => view.element.content.kind === kind), [all, kind])
  const shown = useMemo(
    () => ofKind.filter(view => removed || view.state.state !== 'removed'),
    [ofKind, removed],
  )
  const diagram = useMemo(() => config.diagram(shown), [config, shown])
  if (elements.isPending) return <SkeletonContent label={config.loading} layout="graph" />
  if (elements.isError) return <ErrorLine error={elements.error} />
  if (ofKind.length === 0) {
    return <Nothing>No {config.plural} yet. The Planner writes them when a plan needs them.</Nothing>
  }
  const names = (id: string) => all?.find(view => view.element.id === id)?.element.content.name
  const open = (id?: string) => void navigate({
    to: '/projects/$projectId/state', params: { projectId },
    search: { view: config.view, element: id, removed: removed ? true : undefined },
  })
  const opened = element === undefined ? undefined : ofKind.find(view => view.element.id === element)
  const hasRemoved = ofKind.some(view => view.state.state === 'removed')
  return (
    <div className={cn('grid gap-6', element !== undefined && 'xl:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]')}>
      <div className="min-w-0 space-y-3">
        <ElementCanvas label={config.canvas} nodes={diagram.nodes} edges={diagram.edges} selected={element}
          onOpen={id => open(id)} />
        <nav aria-label={config.list}>
          <ul className="divide-y divide-border/70 overflow-hidden rounded-xl border border-border bg-card">
            {shown.map(({ element: item, state }) => (
              <li key={item.id} className="flex items-center gap-3 px-4 py-2.5 text-sm">
                <StateBadge state={state.state} />
                <Link to="/projects/$projectId/state" params={{ projectId }}
                  search={{ view: config.view, element: item.id, removed: removed ? true : undefined }}
                  aria-current={item.id === element ? 'page' : undefined}
                  className="min-w-0 flex-1 truncate font-medium hover:underline aria-[current=page]:text-accent-line">
                  <span className="me-1 font-mono text-2xs font-normal text-faint-foreground">{item.id}</span> <span dir="auto">{item.content.name}</span>
                </Link>
              </li>
            ))}
          </ul>
        </nav>
        {hasRemoved && (
          <Button variant="outline" size="sm" onClick={() => void navigate({
            to: '/projects/$projectId/state', params: { projectId },
            search: { view: config.view, element, revision, removed: removed ? undefined : true },
          })}>
            {removed ? 'Hide removed' : 'Show removed'}
          </Button>
        )}
      </div>
      {element !== undefined && <div className="min-w-0">
        {opened !== undefined ? (
          <ElementPanel key={opened.element.id} projectId={projectId} view={opened}
            revision={revision} names={names} onClose={() => open()} />
        ) : (
          <Nothing>No {config.noun} {element} in this project.</Nothing>
        )}
      </div>}
    </div>
  )
}
