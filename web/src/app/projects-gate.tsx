// One job: what a page over the person's projects shows until there is one —
// the read under way, why it failed, or the way to a first project.

import { useQuery } from '@tanstack/react-query'
import { FolderPlus } from 'lucide-react'
import type { ReactNode } from 'react'
import { type Project, projectsQuery } from '@/api/projects'
import { useOpenNewProject } from '@/app/new-project'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { DaemonProblem } from './daemon-status'
import { ErrorLine } from './error-line'
import { homeMessages } from './home-messages'
import { Starfield } from './starfield'

/** `children` gets at least one project; the hidden assistant project is not the person's. */
export function ProjectsGate({ pending, children }: {
  /** The page's own shape while the projects are read; cards when it names none. */
  pending?: ReactNode
  children: (projects: Project[]) => ReactNode
}) {
  const t = useMessages(homeMessages)
  const { data, error, refetch, isFetching } = useQuery(projectsQuery)

  if (data === undefined) {
    if (error === null) {
      return pending ?? <SkeletonContent label={t('loading')} layout="cards" className="flex-1 overflow-y-auto px-4 py-14 sm:px-8" />
    }
    return (
      <div className="flex flex-1 items-center justify-center p-4 sm:p-8">
        <DaemonProblem error={error} retry={() => void refetch()} retrying={isFetching} />
      </div>
    )
  }
  // A list read before a failed refresh is still the person's: it stays, and the failure is said above it.
  const stale = error !== null && (
    <div className="px-4 pt-4 sm:px-8"><ErrorLine error={error} onRetry={isFetching ? undefined : () => void refetch()} /></div>
  )
  const projects = data.filter((project) => !project.assistant)
  return <>{stale}{projects.length === 0 ? <FirstProject /> : children(projects)}</>
}

function FirstProject() {
  const t = useMessages(homeMessages)
  const openNewProject = useOpenNewProject()
  return (
    <div className="relative isolate flex flex-1 flex-col items-center justify-center gap-6 p-8 text-center">
      <Starfield />
      <FolderPlus aria-hidden className="size-8 text-muted-foreground" strokeWidth={1.5} />
      <div className="space-y-2">
        <h1 className="font-display text-3xl text-balance text-foreground">{t('firstTitle')}</h1>
        <p className="max-w-sm text-sm text-muted-foreground">{t('firstBody')}</p>
      </div>
      <Button onClick={openNewProject}>{t('newProject')}</Button>
    </div>
  )
}
