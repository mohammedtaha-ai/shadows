// One job: every project with the ways into it.

import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { ArrowUpRight, LibraryBig, Plus } from 'lucide-react'
import { stageQuery } from '@/api/design'
import type { Project } from '@/api/projects'
import { threadsQuery } from '@/api/threads'
import { useOpenNewProject } from '@/app/new-project'
import { Button, buttonVariants } from '@/components/ui/button'
import { Panel } from '@/components/ui/panel'
import { useMessages } from '@/i18n'
import { homeMessages } from '../home-messages'
import { ProjectsGate } from '../projects-gate'
import { StageLine } from '../project/stage-track'
import { ReadLine } from '../read-line'
import { useStanding } from './feed'
import { FollowProjects } from './follow-projects'
import { StandingMark } from './standing-mark'

export function ProjectsPage() {
  const t = useMessages(homeMessages)
  const openNewProject = useOpenNewProject()
  return (
    <ProjectsGate>{(projects) => (
      <div className="flex flex-1 flex-col overflow-y-auto px-4 pt-6 pb-10 sm:px-8">
        <FollowProjects />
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
  const { read, day } = useStanding(projectId)
  return (
    <Panel className="flex min-w-0 flex-col justify-between gap-4 p-4">
      <div className="space-y-1">
        <h2 dir="auto" className="w-fit max-w-full truncate text-[0.9375rem] font-medium text-foreground">
          <Link to="/projects/$projectId" params={{ projectId }} className="rounded-sm outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring/60">
            {project.name}
          </Link>
        </h2>
        {project.directory && (
          // The line itself reads left to right, so a long path is cut at its end and not at its drive.
          <p dir="ltr" className="w-fit max-w-full truncate font-mono text-xs text-muted-foreground" title={project.directory}>
            {project.directory}
          </p>
        )}
      </div>
      <div className="space-y-2">
        <StageLine stage={stage.data?.stage} unread={stage.error !== null} />
        {day !== undefined && <StandingMark of={day} worded />}
        <ReadLine read={[stage, talks, read]} unread={t('projectUnread')} narrow />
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
