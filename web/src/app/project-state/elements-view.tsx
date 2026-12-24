// One job: the project's tables or screens as a diagram, a list and one opened element.
import { useQuery } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { useMemo } from 'react'
import { elementsQuery } from '@/api/project-state'
import { ErrorLine } from '@/app/error-line'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { screenDiagram, tableDiagram, type DiagramWords } from './diagram-layout'
import { projectStateMessages } from './messages'
import { ElementCanvas } from './element-canvas'
import { ElementPanel } from './element-panel'
import { StateBadge } from './state-badge'

const KINDS = {
  table: { view: 'tables', diagram: tableDiagram, canvas: 'tablesCanvas', list: 'tablesList', loading: 'tablesLoading', empty: 'noTablesYet', missing: 'noSuchTable' },
  screen: { view: 'screens', diagram: screenDiagram, canvas: 'screensCanvas', list: 'screensList', loading: 'screensLoading', empty: 'noScreensYet', missing: 'noSuchScreen' },
} as const

export function ElementsView({ kind, projectId, element, revision, removed }: {
  kind: 'table' | 'screen'; projectId: string; element?: string; revision?: number; removed: boolean
}) {
  const t = useMessages(projectStateMessages)
  const config = KINDS[kind]
  const elements = useQuery(elementsQuery(projectId))
  const navigate = useNavigate()
  const all = elements.data
  const ofKind = useMemo(() => (all ?? []).filter(view => view.element.content.kind === kind), [all, kind])
  const shown = useMemo(
    () => ofKind.filter(view => removed || view.state.state !== 'removed'),
    [ofKind, removed],
  )
  const diagram = useMemo(() => {
    const words: DiagramWords = {
      key: t('columnKey'), noRoute: t('noRoute'), leadsTo: (screen, when) => t('leadsTo', { screen, when }),
    }
    return config.diagram(shown, words)
  }, [config, shown, t])
  if (elements.isPending) return <SkeletonContent label={t(config.loading)} layout="graph" />
  if (elements.isError) return <ErrorLine error={elements.error} />
  if (ofKind.length === 0) {
    return <p className="text-sm text-muted-foreground">{t(config.empty)}</p>
  }
  const names = (id: string) => all?.find(view => view.element.id === id)?.element.content.name
  const open = (id?: string) => void navigate({
    to: '/projects/$projectId/state', params: { projectId },
    search: { view: config.view, element: id, removed: removed ? true : undefined },
  })
  const opened = element === undefined ? undefined : ofKind.find(view => view.element.id === element)
  const hasRemoved = ofKind.some(view => view.state.state === 'removed')
  return (
    <div className="grid gap-4 lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
      <div className="min-w-0 space-y-3">
        <ElementCanvas label={t(config.canvas)} nodes={diagram.nodes} edges={diagram.edges} selected={element}
          onOpen={id => open(id)} />
        <nav aria-label={t(config.list)}>
          <ul className="space-y-1 text-sm">
            {shown.map(({ element: item, state }) => (
              <li key={item.id} className="flex flex-wrap items-center gap-2">
                <StateBadge state={state.state} />
                <Link to="/projects/$projectId/state" params={{ projectId }}
                  search={{ view: config.view, element: item.id, removed: removed ? true : undefined }}
                  aria-current={item.id === element ? 'page' : undefined} className="text-accent-line hover:underline">
                  {item.id} <span dir="auto">{item.content.name}</span>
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
            {removed ? t('hideRemoved') : t('showRemoved')}
          </Button>
        )}
      </div>
      <div className="min-w-0">
        {opened !== undefined ? (
          <ElementPanel key={opened.element.id} projectId={projectId} view={opened}
            revision={revision} names={names} onClose={() => open()} />
        ) : element !== undefined ? (
          <p className="text-sm text-muted-foreground">{t(config.missing, { id: element })}</p>
        ) : null}
      </div>
    </div>
  )
}
