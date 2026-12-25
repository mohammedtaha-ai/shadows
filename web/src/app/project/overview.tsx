// One job: a project at a glance: its stage, how it stands, its plans, and its latest work.
import { useQueries, useQuery } from '@tanstack/react-query'
import { Link, getRouteApi } from '@tanstack/react-router'
import { ArrowRight, MessageSquarePlus, Workflow } from 'lucide-react'
import { stageQuery, visionQuery } from '@/api/design'
import { conversationRolesQuery, roleAppearance } from '@/api/conversation-roles'
import { projectsQuery } from '@/api/projects'
import { threadsQuery } from '@/api/threads'
import { planProgressQuery, plansQuery } from '@/api/workflows'
import { DaySections, FinishedSection, StandingLine, useRowReturn, useStanding, useVisit, WhatChanged, WhereLines } from '@/app/home'
import { Nothing, ownLine, Rows, Section, rowClass } from '@/app/home/section'
import { FolderBranch } from '@/app/panels'
import { useStateLabel } from '@/app/workflows/plan-state'
import { buttonVariants } from '@/components/ui/button'
import { SkeletonContent, SkeletonText } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { ReadLine } from '../read-line'
import { RoleIcon } from '../role-icon'
import { FirstSteps } from './first-steps'
import { PlanProgressBar } from './plan-progress'
import { StageTrack } from './stage-track'
import { useMessages } from '@/i18n'
import { projectMessages } from './messages'
import { useUnbegunFolder } from './unbegun-folder'
import { useSettingNames } from '@/app/setting-names'

const route = getRouteApi('/projects/$projectId')

export function ProjectOverview() {
  const names = useSettingNames()
  const t = useMessages(projectMessages)
  const stateLabel = useStateLabel()
  const { projectId } = route.useParams()
  const projects = useQuery(projectsQuery)
  const project = projects.data?.find(entry => entry.id === projectId)
  const stage = useQuery(stageQuery(projectId))
  const folder = useUnbegunFolder(projectId)
  const vision = useQuery(visionQuery(projectId))
  const purpose = vision.data?.content.purpose[0]
  const standing = useStanding(projectId)
  const { look, read: recent } = useVisit(projectId)
  const plans = useQuery(plansQuery(projectId))
  const shownPlans = plans.data?.slice(0, 4) ?? []
  // Each row draws its own progress; read here too, so one line can say what is missing and ask again.
  const progress = useQueries({ queries: shownPlans.map(plan => planProgressQuery(plan.id, plan.version)) })
  const threads = useQuery(threadsQuery(projectId))
  const { data: catalog } = useQuery(conversationRolesQuery(projectId))
  const returned = useRowReturn()
  if (project === undefined) return <div className="p-8">
    {projects.error !== null ? <ErrorLine error={projects.error} onRetry={() => void projects.refetch()} /> : projects.isPending
      ? <SkeletonContent label={t('opening')} layout="detail" /> : <p className="text-sm text-muted-foreground">{t('gone')}</p>}
  </div>
  return (
    <div className="flex-1 overflow-y-auto">
      <div className="mx-auto max-w-4xl space-y-8 px-4 py-6 sm:px-8 sm:py-8">
        <header className="flex flex-wrap items-start justify-between gap-4">
          <div className="min-w-0 flex-1 basis-72 space-y-1">
            <h1 className="font-display text-3xl text-foreground"><bdi>{project.name}</bdi></h1>
            {purpose !== undefined && <p dir="auto" className="w-fit max-w-2xl text-start text-sm text-muted-foreground">{purpose.text}</p>}
            {project.directory !== null && <div className="pt-1"><FolderBranch projectId={projectId} /></div>}
          </div>
          <Link to="/projects/$projectId/new" params={{ projectId }} className={buttonVariants()}>
            <MessageSquarePlus aria-hidden />{t('talk')}
          </Link>
        </header>
        <WhatChanged projectId={projectId} look={look} read={recent} returned={returned} />
        <ReadLine read={look === null ? [stage, vision, recent] : [stage, vision]} />
        {stage.isPending && <SkeletonText label={t('readingStage')} className="h-9 w-64" />}
        <FirstSteps projectId={projectId} />
        {!folder.holds && !folder.looking && <WhereLines projectId={projectId} recent={recent} day={standing.day} stage={stage.data?.stage} />}
        {stage.data !== undefined && !folder.holds && !folder.looking && <StageTrack projectId={projectId} stage={stage.data.stage} missing={stage.data.missing} />}

        <StandingLine standing={standing} on="project" />
        {standing.day !== undefined && <DaySections day={standing.day} />}

        <Section title={t('plans')} count={plans.data?.length} aside={<More projectId={projectId} view="plans" />}>
          <ReadLine read={[plans, ...progress]} />
          {plans.isPending && <SkeletonContent label={t('readingPlans')} />}
          {plans.data?.length === 0 && <Nothing>{t('noPlan')}</Nothing>}
          {shownPlans.length > 0 && <Rows>{shownPlans.map(plan => (
            <li key={plan.id}>
              <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: plan.id }} className={rowClass}>
                <Workflow aria-hidden className="size-4 shrink-0 text-muted-foreground" />
                <span className="min-w-0 flex-1">
                  <span dir="auto" className={ownLine}>{plan.title}</span>
                  <span className="block text-xs text-muted-foreground">{stateLabel(plan)}</span>
                </span>
                <PlanProgressBar plan={plan} />
              </Link>
            </li>
          ))}</Rows>}
        </Section>

        {(standing.day !== undefined || standing.read.error !== null) && <FinishedSection day={standing.day} projectId={projectId} />}

        <Section title={t('conversations')} count={threads.data?.length}>
          <ReadLine read={threads} />
          {threads.isPending && <SkeletonContent label={t('readingThreads')} />}
          {threads.data?.length === 0 && <Nothing>{t('noConversation')}</Nothing>}
          {threads.data !== undefined && threads.data.length > 0 && <Rows>{threads.data.slice(0, 5).map(thread => {
            const role = thread.agent_role == null ? undefined : roleAppearance(catalog, thread.agent_role)
            return <li key={thread.id}>
              <Link to="/projects/$projectId/threads/$threadId" params={{ projectId, threadId: thread.id }} className={rowClass}>
                {role && <RoleIcon {...role} />}
                <span dir="auto" className="min-w-0 truncate text-sm font-medium">{thread.title}</span>
                <span className="ms-auto shrink-0 text-xs text-muted-foreground">{role && names.name('role', role.role, role.label)}</span>
              </Link>
            </li>
          })}</Rows>}
        </Section>
      </div>
    </div>
  )
}

function More({ projectId, view }: { projectId: string; view: 'plans' }) {
  const t = useMessages(projectMessages)
  return <Link to="/projects/$projectId/workspace" params={{ projectId }} search={{ view }}
    className="inline-flex items-center gap-1 text-muted-foreground hover:text-foreground">{t('allPlans')}<ArrowRight aria-hidden className="size-3.5 rtl:-scale-x-100" /></Link>
}
