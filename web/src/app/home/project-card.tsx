// One job: one project as a card: where it is, what comes next, and the ways into it.
import { useQuery, type UseQueryResult } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { ArrowUpRight, LibraryBig } from 'lucide-react'
import { stageQuery } from '@/api/design'
import type { Project } from '@/api/projects'
import type { Recent } from '@/api/recent'
import { threadsQuery } from '@/api/threads'
import { buttonVariants } from '@/components/ui/button'
import { Panel } from '@/components/ui/panel'
import { useMessages } from '@/i18n'
import { homeMessages } from '../home-messages'
import { StageLine } from '../project/stage-track'
import { ReadLine } from '../read-line'
import { useStanding } from './feed'
import type { Look } from './last-look'
import { NewSince } from './new-since'
import { StandingMark } from './standing-mark'
import { hasPlan } from './where'
import { WhereLines } from './where-lines'

/** The name leads to the project's overview; the two buttons go straight to work. */
export function ProjectCard({ project, recent, seen }: {
  project: Project; recent: UseQueryResult<Recent>
  /** When its page was last seen in this browser; without it nothing is told as new. */
  seen: Look | undefined
}) {
  const t = useMessages(homeMessages)
  const { id: projectId } = project
  // The stages lead to the first plan; from there on its tasks tell more.
  const unplanned = hasPlan(recent.data?.projects.find(row => row.project_id === projectId)) === false
  const stage = useQuery({ ...stageQuery(projectId), enabled: unplanned })
  const talks = useQuery(threadsQuery(projectId))
  const threads = talks.data
  const { read, day } = useStanding(projectId)
  return (
    <Panel className="flex min-w-0 flex-col gap-4 p-4">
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
      <div className="flex-1 space-y-2">
        {day !== undefined && <StandingMark of={day} worded />}
        <WhereLines projectId={projectId} recent={recent} day={day} stage={stage.data?.stage} />
        <NewSince projectId={projectId} recent={recent.data} seen={seen} />
        {unplanned && <StageLine stage={stage.data?.stage} unread={stage.error !== null} />}
        <ReadLine read={unplanned ? [stage, talks, read, recent] : [talks, read, recent]} unread={t('projectUnread')} narrow />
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
