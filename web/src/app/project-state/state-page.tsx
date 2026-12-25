// One job: the project's screens, tables, mockups and built state, read only.
import { useNavigate, useParams, useSearch } from '@tanstack/react-router'
import { ProjectPageFrame } from '@/app/project/page-frame'
import { BoardView } from './board-view'
import { ScreensView } from './screens-view'
import { StageLine, StateView } from './state-view'
import { TablesView } from './tables-view'
import { WhereView } from './where-view'
import { MockupBrowser } from '../mockup-browser'

export function ProjectStatePage() {
  const { projectId } = useParams({ from: '/projects/$projectId/state' })
  const { view, part, element, removed, topic, mockup_id, revision } = useSearch({ from: '/projects/$projectId/state' })
  const navigate = useNavigate()
  return (
    <ProjectPageFrame projectId={projectId} page={view ?? 'state'}>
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
          <div key={projectId} className="space-y-6">
            <StageLine projectId={projectId} part={part} />
            <BoardView projectId={projectId} />
            <StateView projectId={projectId} part={part} removed={removed === true} />
          </div>
        )}
    </ProjectPageFrame>
  )
}
