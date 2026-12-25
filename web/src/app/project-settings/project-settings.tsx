import { useQuery } from '@tanstack/react-query'
import { getRouteApi } from '@tanstack/react-router'
import { projectsQuery } from '@/api/projects'
import { EnvironmentSettings } from '@/app/environment'
import { ProjectPermissions } from '@/app/permissions'
import { WorkSettings } from '@/app/works'
import { StructureSettings } from '@/app/structure/structure-settings'
import { AgentSettings } from './agent-settings'
import { CodeIndex } from './code-index'
import { ProjectModes } from './project-modes'
import { RemoveProject } from './remove-project'
import { SettingsNav } from './settings-nav'
import { SkeletonContent } from '@/components/ui/skeleton'
import { Ltr, useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { projectSettingsMessages } from './messages'

const route = getRouteApi('/projects/$projectId/settings')

export function ProjectSettings() {
  const t = useMessages(projectSettingsMessages)
  const { projectId } = route.useParams()
  const { section, agent_role: role, cli, panel } = route.useSearch()
  const projects = useQuery(projectsQuery)
  const project = projects.data?.find((p) => p.id === projectId)
  const shown = section ?? 'agents'

  return (
    <div className="h-full overflow-y-auto">
      <div className="mx-auto max-w-2xl space-y-6 px-6 py-8">
        <header className="space-y-1">
          <h1 className="text-base font-medium">{t('pageTitle')}</h1>
          {project !== undefined && (
            <p className="text-xs text-faint-foreground">
              <span dir="auto">{project.name}</span>
              {project.directory != null && (
                <span className="ms-2 font-mono break-all"><Ltr>{project.directory}</Ltr></span>
              )}
            </p>
          )}
        </header>
        <SettingsNav section={shown} />
        {/* Most of what is below changes the project itself, so it waits for it. */}
        {projects.error !== null && <ErrorLine error={projects.error} onRetry={() => void projects.refetch()} />}
        {projects.isPending && <SkeletonContent label={t('loadingProject')} layout="form" />}
        <div>
          {shown === 'agents' && (
            <AgentSettings
              projectId={projectId}
              role={role}
              cli={cli}
              panel={panel}
            />
          )}
          {shown === 'work' && <WorkSettings key={`work-${projectId}`} projectId={projectId} />}
          {shown === 'permissions' && <ProjectPermissions key={`permissions-${projectId}`} projectId={projectId} />}
          {shown === 'environment' && <EnvironmentSettings key={`environment-${projectId}`} projectId={projectId} />}
          {shown === 'structure' && <StructureSettings key={`structure-${projectId}`} projectId={projectId} />}
          {shown === 'modes' && project !== undefined && <ProjectModes key={`modes-${projectId}`} project={project} />}
          {shown === 'code' && project !== undefined && <CodeIndex key={`code-${projectId}`} project={project} />}
          {shown === 'general' && project !== undefined && <RemoveProject key={`remove-${projectId}`} project={project} />}
        </div>
      </div>
    </div>
  )
}
