import { useQuery } from '@tanstack/react-query'
import { getRouteApi } from '@tanstack/react-router'
import { useState } from 'react'
import { projectsQuery } from '@/api/projects'
import { AgentSettings } from './agent-settings'
import { CodeIndex } from './code-index'
import { ProjectModes } from './project-modes'
import { RemoveProject } from './remove-project'
import { type Drafts, DraftsContext } from './settings-drafts'
import { SettingsNav } from './settings-nav'

const route = getRouteApi('/projects/$projectId/settings')

export function ProjectSettings() {
  const { projectId } = route.useParams()
  const { setup, section, agent_role: role, cli, panel } = route.useSearch()
  const project = useQuery(projectsQuery).data?.find((p) => p.id === projectId)
  const onboarding = setup === 'ui-ux'
  const shown = section ?? 'agents'
  const [drafts] = useState<Drafts>(() => new Map())

  return (
    <div className="h-full overflow-y-auto">
      <div className="mx-auto max-w-2xl space-y-6 px-6 py-8">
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
        <SettingsNav section={shown} />
        {/* The router keeps this page mounted when only the project changes; drafts are kept per project. */}
        <DraftsContext.Provider value={drafts}>
          {shown === 'agents' && (
            <AgentSettings
              projectId={projectId}
              role={onboarding ? 'ui_ux' : role}
              cli={onboarding ? 'claude-code' : cli}
              panel={panel}
              focusSetup={onboarding}
            />
          )}
          {shown === 'modes' && project !== undefined && <ProjectModes key={`modes-${projectId}`} project={project} />}
          {shown === 'code' && project !== undefined && <CodeIndex key={`code-${projectId}`} project={project} />}
          {shown === 'general' && project !== undefined && <RemoveProject key={`remove-${projectId}`} project={project} />}
        </DraftsContext.Provider>
      </div>
    </div>
  )
}
