// One job: the project's screens, tables, mockups and built state, read only.
import { useNavigate, useParams, useSearch } from '@tanstack/react-router'
import { ProjectPageFrame } from '@/app/project/page-frame'
import { ScreensView } from './screens-view'
import { StateView } from './state-view'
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
          <StateView key={projectId} projectId={projectId} part={part} removed={removed === true} />
        )}
    </ProjectPageFrame>
  )
}
