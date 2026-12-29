// One job: every project as a card that leads into it.
import { tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { FolderPlus, MessageSquarePlus, Plus } from 'lucide-react'
import { stageQuery, waitingCount, waitingQuery } from '@/api/design'
import type { Project } from '@/api/projects'
import { threadsQuery } from '@/api/threads'
import { useOpenNewProject } from '@/app/new-project'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { DaemonProblem } from '../daemon-status'
import { StageLine } from '../project/stage-track'
import { useWorkProjects } from './feed'

export function ProjectsPage() {
  const { status, error, refetch, isFetching, projects } = useWorkProjects()
  const openNewProject = useOpenNewProject()
  if (status === 'error') return (
    <div className="flex flex-1 items-center justify-center p-8">
      <DaemonProblem error={error} retry={() => void refetch()} retrying={isFetching} />
    </div>
  )
  if (projects === undefined) return <SkeletonContent label={tr('home.loadingProjects')} layout="cards" className="flex-1 overflow-y-auto px-8 py-8" />
  if (projects.length === 0) return <FirstProject />
  return (
    <div className="flex-1 overflow-y-auto">
      <div className="mx-auto max-w-5xl space-y-6 px-4 py-6 sm:px-8 sm:py-8">
        <header className="flex flex-wrap items-end justify-between gap-3">
          <div className="space-y-1">
            <h1 className="text-xl font-semibold tracking-tight">{tr('home.projects')}</h1>
            <p className="text-sm text-muted-foreground">{tr('home.eachOneIsAFolderOnThis')}</p>
          </div>
          <Button onClick={openNewProject}><Plus aria-hidden />{tr('home.newProject')}</Button>
        </header>
        <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
          {projects.map(project => <ProjectCard key={project.id} project={project} />)}
        </div>
      </div>
    </div>
  )
}

export function FirstProject() {
  const openNewProject = useOpenNewProject()
  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-5 p-8 text-center">
      <span className="grid size-14 place-items-center rounded-2xl bg-accent text-accent-foreground"><FolderPlus aria-hidden className="size-6" /></span>
      <div className="space-y-1.5">
        <h1 className="text-lg font-semibold">{tr('home.createYourFirstProject')}</h1>
        <p className="max-w-sm text-sm text-muted-foreground">
          {tr('home.aProjectIsAFolderOnThis')}
        </p>
      </div>
      <Button size="lg" onClick={openNewProject}>{tr('home.newProject')}</Button>
    </div>
  )
}

export function ProjectCard({ project }: { project: Project }) {
  const { id: projectId } = project
  const stage = useQuery(stageQuery(projectId)).data
  const threads = useQuery(threadsQuery(projectId)).data
  const waiting = waitingCount(useQuery(waitingQuery(projectId)).data)
  return (
    <article className="relative flex min-w-0 flex-col gap-3 rounded-xl border border-border bg-card p-4 transition-colors focus-within:border-accent-line/50 hover:border-accent-line/50">
      <div className="min-w-0 space-y-0.5">
        <div className="flex items-center gap-2">
          <h2 className="min-w-0 flex-1 truncate text-sm font-semibold">
            <Link to="/projects/$projectId" params={{ projectId }} className="outline-none after:absolute after:inset-0 after:rounded-xl focus-visible:after:ring-3 focus-visible:after:ring-ring/50">
              <bdi>{project.name}</bdi>
            </Link>
          </h2>
          {waiting > 0 && <span className="shrink-0 rounded-full bg-warning/15 px-2 py-0.5 text-2xs font-semibold text-warning">{tr('home.waiting', { waiting })}</span>}
        </div>
        {project.directory != null && <p dir="ltr" className="truncate font-mono text-2xs text-faint-foreground" title={project.directory}>{project.directory}</p>}
      </div>
      <StageLine stage={stage?.stage} />
      <div className="mt-auto flex items-center justify-between gap-2 text-xs text-muted-foreground">
        <span>{threads === undefined ? ' ' : threads.length === 0 ? tr('home.noConversationYet') : tr('home.conversations', { count: threads.length })}</span>
        <Link to="/projects/$projectId/new" params={{ projectId }} aria-label={tr('home.talkToThePlannerOf', { project: project.name })} title={tr('home.newConversation')}
          className="relative z-10 grid size-7 place-items-center rounded-lg text-muted-foreground outline-none hover:bg-accent hover:text-accent-foreground focus-visible:ring-3 focus-visible:ring-ring/50">
          <MessageSquarePlus aria-hidden className="size-4" />
        </Link>
      </div>
    </article>
  )
}
