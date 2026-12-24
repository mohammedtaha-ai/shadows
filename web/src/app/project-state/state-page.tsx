// The project's state page: its tabs over one project, read only.
import { Link, useNavigate, useParams, useSearch } from '@tanstack/react-router'
import { cn } from 'cn'
import { Activity } from 'lucide-react'
import { Panel } from '@/components/ui/panel'
import { ScreensView } from './screens-view'
import { StateView } from './state-view'
import { TablesView } from './tables-view'
import { WhereView } from './where-view'
import { MockupBrowser } from '../mockup-browser'
import { useMessages } from '@/i18n'
import { projectStateMessages } from './messages'

const tab = (active: boolean) =>
  cn(
    'rounded-lg px-3 py-1.5 transition-all',
    active ? 'pill-active' : 'text-muted-foreground hover:bg-accent-line/10 hover:text-foreground',
  )

export function ProjectStatePage() {
  const { projectId } = useParams({ from: '/projects/$projectId/state' })
  const { view, part, element, removed, topic, mockup_id, revision } = useSearch({ from: '/projects/$projectId/state' })
  const t = useMessages(projectStateMessages)
  const navigate = useNavigate()
  const activeView = view ?? 'state'
  return (
    <main className="flex-1 overflow-y-auto bg-background p-6">
      <div className="mx-auto max-w-6xl space-y-6">
        <Panel className="flex flex-wrap items-center justify-between gap-4 px-5 py-4">
          <div className="flex items-center gap-3">
            <div className="flex size-9 items-center justify-center rounded-xl border border-accent-line/35 bg-accent-line/15">
              <Activity aria-hidden className="size-4 text-accent-line" />
            </div>
            <h1 className="text-lg font-semibold tracking-tight text-foreground">{t('pageTitle')}</h1>
          </div>
          <nav
            className="flex flex-wrap items-center gap-1.5 rounded-xl border border-border bg-input-background p-1 text-xs font-medium"
            aria-label={t('sectionsLabel')}
          >
            <Link to="/projects/$projectId/workspace" params={{ projectId }} className={tab(false)}>
              {t('tabWorkspace')}
            </Link>
            <Link
              to="/projects/$projectId/state"
              params={{ projectId }}
              search={{ view: 'state' }}
              className={tab(activeView === 'state')}
            >
              {t('tabState')}
            </Link>
            <Link
              to="/projects/$projectId/state"
              params={{ projectId }}
              search={{ view: 'tables' }}
              className={tab(activeView === 'tables')}
            >
              {t('tabTables')}
            </Link>
            <Link
              to="/projects/$projectId/state"
              params={{ projectId }}
              search={{ view: 'screens' }}
              className={tab(activeView === 'screens')}
            >
              {t('tabScreens')}
            </Link>
            <Link to="/projects/$projectId/state" params={{ projectId }} search={{ view: 'mockups' }}
              className={tab(activeView === 'mockups')}>{t('tabMockups')}</Link>
            <Link
              to="/projects/$projectId/state"
              params={{ projectId }}
              search={{ view: 'where' }}
              className={tab(activeView === 'where')}
            >
              {t('tabWhere')}
            </Link>
          </nav>
        </Panel>
        {view === 'tables' ? (
          <TablesView key={projectId} projectId={projectId} element={element} removed={removed === true} />
        ) : view === 'screens' ? (
          <ScreensView key={projectId} projectId={projectId} element={element} revision={revision} removed={removed === true} />
        ) : view === 'mockups' ? (
          <MockupBrowser key={`${projectId}:${element ?? ''}`} projectId={projectId} screenId={element}
            selection={mockup_id && revision ? { mockup_id, revision } : null}
            onSelect={selection => { void navigate({ to: '/projects/$projectId/state', params: { projectId },
              search: { view: 'mockups', element, ...selection } }) }} />
        ) : view === 'where' ? (
          <WhereView key={projectId} projectId={projectId} topic={topic} />
        ) : (
          <StateView key={projectId} projectId={projectId} part={part} removed={removed === true} />
        )}
      </div>
    </main>
  )
}
