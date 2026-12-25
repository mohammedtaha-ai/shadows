// One job: every project with the ways into it.

import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { ArrowUpRight, LibraryBig, Plus } from 'lucide-react'
import { stageQuery, waitingQuery } from '@/api/design'
import type { Project } from '@/api/projects'
import { threadsQuery } from '@/api/threads'
import { useOpenNewProject } from '@/app/new-project'
import { Button, buttonVariants } from '@/components/ui/button'
import { Panel } from '@/components/ui/panel'
import { useMessages } from '@/i18n'
import { homeMessages } from '../home-messages'
import { ProjectsGate } from '../projects-gate'
import { StageLine } from '../project/stage-track'
import { NeedsMark } from './needs-mark'
import { UnreadLine } from './unread-line'

export function ProjectsPage() {
  const t = useMessages(homeMessages)
  const openNewProject = useOpenNewProject()
  return (
    <ProjectsGate>{(projects) => (
      <div className="flex flex-1 flex-col overflow-y-auto px-4 pt-6 pb-10 sm:px-8">
        <div className="mx-auto flex w-full max-w-4xl flex-col gap-6">
          <header className="flex flex-wrap items-end justify-between gap-3">
            <div className="space-y-1">
              <h1 className="font-display text-3xl text-foreground">{t('title')}</h1>
              <p className="text-sm text-muted-foreground">{t('choose')}</p>
            </div>
            <Button onClick={openNewProject}><Plus aria-hidden />{t('newProject')}</Button>
          </header>
          <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
            {projects.map((project) => (
              <ProjectCard key={project.id} project={project} />
            ))}
          </div>
        </div>
      </div>
    )}</ProjectsGate>
  )
}

/** The name leads to the project's overview; the two buttons go straight to work. */
export function ProjectCard({ project }: { project: Project }) {
  const t = useMessages(homeMessages)
  const { id: projectId } = project
  const stage = useQuery(stageQuery(projectId))
  const talks = useQuery(threadsQuery(projectId))
  const threads = talks.data
  const queue = useQuery(waitingQuery(projectId))
  const waiting = queue.data?.items.length ?? 0
  return (
    <Panel className="flex min-w-0 flex-col justify-between gap-4 p-4">
      <div className="space-y-1">
        <div className="flex items-center gap-2">
          <h2 dir="auto" className="min-w-0 truncate text-[0.9375rem] font-medium text-foreground">
            <Link to="/projects/$projectId" params={{ projectId }} className="rounded-sm outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring/60">
              {project.name}
            </Link>
          </h2>
          {queue.error !== null || queue.isPending ? <NeedsMark count={waiting} pending={queue.isPending} error={queue.error} />
            : waiting > 0 && <span className="ms-auto shrink-0 rounded-full bg-warning/15 px-2 py-0.5 text-2xs font-medium text-warning">{t('waitingCount', { n: waiting })}</span>}
        </div>
        {project.directory && (
          // The line itself reads left to right, so a long path is cut at its end and not at its drive.
          <p dir="ltr" className="w-fit max-w-full truncate font-mono text-xs text-muted-foreground" title={project.directory}>
            {project.directory}
          </p>
        )}
      </div>
      <div className="space-y-2">
        <StageLine stage={stage.data?.stage} unread={stage.error !== null} />
        <UnreadLine reads={[stage, talks, queue]} words={t('projectUnread')} />
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <Link to="/projects/$projectId/new" params={{ projectId }} className={buttonVariants({ variant: 'secondary', size: 'sm' })}>
          {t('openPlanner')}
          <ArrowUpRight aria-hidden className="rtl:-scale-x-100" />
        </Link>
        <Link to="/projects/$projectId/workspace" params={{ projectId }} className={buttonVariants({ variant: 'ghost', size: 'sm' })}>
          <LibraryBig aria-hidden />
          {t('designMap')}
        </Link>
        {threads !== undefined && <span className="ms-auto text-xs text-muted-foreground">
          {threads.length === 0 ? t('noConversation') : threads.length === 1 ? t('oneConversation') : t('manyConversations', { n: threads.length })}
        </span>}
        {talks.isPending && <span role="img" aria-label={t('readingConversations')} className="ms-auto text-xs text-muted-foreground">…</span>}
      </div>
    </Panel>
  )
}
