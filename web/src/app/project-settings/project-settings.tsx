import { useQuery } from '@tanstack/react-query'
import { getRouteApi } from '@tanstack/react-router'
import { projectsQuery } from '@/api/projects'
import { AgentSetup } from './agent-setup'
import { CodeIndex } from './code-index'
import { DesignerSettings } from './designer-settings'
import { InstructionsEditor } from './instructions-editor'
import { PlannerSwitches } from './planner-switches'
import { ProjectModes } from './project-modes'
import { RemoveProject } from './remove-project'

const route = getRouteApi('/projects/$projectId/settings')

export function ProjectSettings() {
  const { projectId } = route.useParams()
  const { setup } = route.useSearch()
  const project = useQuery(projectsQuery).data?.find((p) => p.id === projectId)

  return (
    <div className="h-full overflow-y-auto">
      <div className="mx-auto max-w-2xl space-y-8 px-6 py-8">
        <header className="space-y-1">
          <h1 className="text-base font-medium">Project settings</h1>
          {project !== undefined && (
            <p className="text-xs text-faint-foreground">
              <span dir="auto">{project.name}</span>
              {project.directory != null && (
                <span className="ml-2 font-mono">{project.directory}</span>
              )}
            </p>
          )}
        </header>
        {/* The router keeps this page mounted when only the project changes. */}
        {project !== undefined && (
          <AgentSetup key={projectId} projectId={projectId} focused={setup === 'ui-ux'} />
        )}
        <InstructionsEditor key={`instructions-${projectId}`} projectId={projectId} />
        {project !== undefined && (
          <ProjectModes key={`modes-${projectId}`} project={project} />
        )}
        {project !== undefined && (
          <PlannerSwitches key={`planner-${projectId}`} project={project} />
        )}
        {project !== undefined && <DesignerSettings key={`designer-${projectId}`} projectId={projectId} />}
        {project !== undefined && (
          <>
            <CodeIndex key={`code-${projectId}`} project={project} />
            <RemoveProject key={`remove-${projectId}`} project={project} />
          </>
        )}
      </div>
    </div>
  )
}
