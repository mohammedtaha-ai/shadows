import { useQuery } from '@tanstack/react-query'
import { getRouteApi } from '@tanstack/react-router'
import { projectsQuery } from '@/api/projects'
import { AgentSettings } from './agent-settings'
import { CodeIndex } from './code-index'
import { ProjectModes } from './project-modes'
import { RemoveProject } from './remove-project'
import { SettingsNav } from './settings-nav'
import { Ltr, useMessages } from '@/i18n'
import { projectSettingsMessages } from './messages'

const route = getRouteApi('/projects/$projectId/settings')

export function ProjectSettings() {
  const t = useMessages(projectSettingsMessages)
  const { projectId } = route.useParams()
  const { setup, section, agent_role: role, cli, panel } = route.useSearch()
  const project = useQuery(projectsQuery).data?.find((p) => p.id === projectId)
  const onboarding = setup === 'ui-ux'
  const shown = section ?? 'agents'

  return (
    <div className="h-full overflow-y-auto">
      <div className="mx-auto max-w-2xl space-y-6 px-6 py-8">
        <header data-sidebar-toggle-space className="space-y-1">
          <h1 className="text-base font-medium">{t('pageTitle')}</h1>
          {project !== undefined && (
            <p className="text-xs text-faint-foreground">
              <span dir="auto">{project.name}</span>
              {project.directory != null && (
                <span className="ms-2 font-mono"><Ltr>{project.directory}</Ltr></span>
              )}
            </p>
          )}
        </header>
        <SettingsNav section={shown} />
        <div>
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
        </div>
      </div>
    </div>
  )
}
