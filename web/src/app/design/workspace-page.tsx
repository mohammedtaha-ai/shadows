// One job: the design and planning pages kept at the project's workspace address.
import { useParams, useSearch } from '@tanstack/react-router'
import { ProjectPageFrame } from '@/app/project/page-frame'
import { DecisionsView } from './decisions-view'
import { AnalysisView } from './analysis-view'
import { VisionEditor } from './vision-editor'
import { RoadmapView } from './roadmap-view'
import { WorkspacePlans } from './workspace-plans'
import { StandardsView } from './standards-view'
import { ProjectStructureView } from '@/app/structures/project-structure'

export function WorkspacePage() {
  const { projectId } = useParams({ from: '/projects/$projectId/workspace' })
  const { view, outcome } = useSearch({ from: '/projects/$projectId/workspace' })
  return (
    <ProjectPageFrame projectId={projectId} page={view ?? 'vision'}>
      {view === 'analysis' ? (
        <AnalysisView key={projectId} projectId={projectId} />
      ) : view === 'standards' ? (
        <div key={projectId} className="space-y-8">
          <ProjectStructureView projectId={projectId} />
          <StandardsView projectId={projectId} />
        </div>
      ) : view === 'roadmap' ? (
        <RoadmapView key={projectId} projectId={projectId} selected={outcome} />
      ) : view === 'plans' ? (
        <WorkspacePlans key={projectId} projectId={projectId} />
      ) : view === 'decisions' ? (
        <DecisionsView key={projectId} projectId={projectId} />
      ) : (
        <VisionEditor key={projectId} projectId={projectId} />
      )}
    </ProjectPageFrame>
  )
}
