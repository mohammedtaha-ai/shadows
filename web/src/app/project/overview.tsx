// One job: a project at a glance: its stage, what it needs from the person, what runs, and its latest work.
import { useQueries, useQuery } from '@tanstack/react-query'
import { Link, getRouteApi } from '@tanstack/react-router'
import { ArrowRight, MessageSquarePlus, Workflow } from 'lucide-react'
import { stageQuery, visionQuery, waitingQuery } from '@/api/design'
import { conversationRolesQuery, roleAppearance } from '@/api/conversation-roles'
import { projectsQuery } from '@/api/projects'
import { projectExecutionsQuery } from '@/api/runs'
import { threadsQuery } from '@/api/threads'
import { planProgressQuery, plansQuery } from '@/api/workflows'
import { UnreadLine } from '@/app/home'
import { ExecutionRow, WaitingRow } from '@/app/home/rows'
import { Nothing, Rows, Section, rowClass } from '@/app/home/section'
import { useStateLabel } from '@/app/workflows/plan-state'
import { buttonVariants } from '@/components/ui/button'
import { SkeletonContent, SkeletonText } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { RoleIcon } from '../role-icon'
import { PlanProgressBar } from './plan-progress'
import { StageTrack } from './stage-track'
import { useMessages } from '@/i18n'
import { projectMessages } from './messages'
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
  const vision = useQuery(visionQuery(projectId))
  const purpose = vision.data?.content.purpose[0]
  const waiting = useQuery(waitingQuery(projectId))
  const executions = useQuery(projectExecutionsQuery(projectId))
  const plans = useQuery(plansQuery(projectId))
  const shownPlans = plans.data?.slice(0, 4) ?? []
  // Each row draws its own progress; read here too, so one line can say what is missing and ask again.
  const progress = useQueries({ queries: shownPlans.map(plan => planProgressQuery(plan.id, plan.version)) })
  const threads = useQuery(threadsQuery(projectId))
  const { data: catalog } = useQuery(conversationRolesQuery(projectId))
  if (project === undefined) return <div className="p-8">
    {projects.error !== null ? <ErrorLine error={projects.error} onRetry={() => void projects.refetch()} /> : projects.isPending
      ? <SkeletonContent label={t('opening')} layout="detail" /> : <p className="text-sm text-muted-foreground">{t('gone')}</p>}
  </div>
  const items = waiting.data?.items ?? []
  const shownRuns = [...executions.data ?? []].sort((a, b) => Number(b.state === 'running') - Number(a.state === 'running')).slice(0, 4)
  return (
    <div className="flex-1 overflow-y-auto">
      <div className="mx-auto max-w-4xl space-y-8 px-4 py-6 sm:px-8 sm:py-8">
        <header className="flex flex-wrap items-start justify-between gap-4">
          <div className="min-w-0 flex-1 basis-72 space-y-1">
            <h1 className="font-display text-3xl text-foreground"><bdi>{project.name}</bdi></h1>
            {purpose !== undefined && <p dir="auto" className="max-w-2xl text-start text-sm text-muted-foreground">{purpose.text}</p>}
          </div>
          <Link to="/projects/$projectId/new" params={{ projectId }} className={buttonVariants()}>
            <MessageSquarePlus aria-hidden />{t('talk')}
          </Link>
        </header>
        <UnreadLine reads={[stage, vision]} />
        {stage.isPending && <SkeletonText label={t('readingStage')} className="h-9 w-64" />}
        {stage.data !== undefined && <StageTrack projectId={projectId} stage={stage.data.stage} missing={stage.data.missing} />}

        {(items.length > 0 || waiting.isPending || waiting.error !== null) && <Section title={t('needsYou')} count={items.length}>
          <UnreadLine reads={[waiting]} />
          {waiting.isPending && <SkeletonContent label={t('readingNeeds')} />}
          {items.length > 0 && <Rows>{items.slice(0, 5).map(item => <WaitingRow key={`${item.kind}:${item.id}`} of={{ project, item }} />)}</Rows>}
        </Section>}

        <Section title={t('plans')} count={plans.data?.length} aside={<More projectId={projectId} view="plans" />}>
          <UnreadLine reads={[plans, ...progress]} />
          {plans.isPending && <SkeletonContent label={t('readingPlans')} />}
          {plans.data?.length === 0 && <Nothing>{t('noPlan')}</Nothing>}
          {shownPlans.length > 0 && <Rows>{shownPlans.map(plan => (
            <li key={plan.id}>
              <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: plan.id }} className={rowClass}>
                <Workflow aria-hidden className="size-4 shrink-0 text-muted-foreground" />
                <span className="min-w-0 flex-1">
                  <span dir="auto" className="block truncate text-start text-sm font-medium">{plan.title}</span>
                  <span className="block text-xs text-muted-foreground">{stateLabel(plan)}</span>
                </span>
                <PlanProgressBar plan={plan} />
              </Link>
            </li>
          ))}</Rows>}
        </Section>

        {(shownRuns.length > 0 || executions.isPending || executions.error !== null) && <Section title={t('executors')}>
          <UnreadLine reads={[executions]} />
          {executions.isPending && <SkeletonContent label={t('readingRuns')} />}
          {shownRuns.length > 0 && <Rows>{shownRuns.map(item => <ExecutionRow key={item.id} of={{ project, item }} />)}</Rows>}
        </Section>}

        <Section title={t('conversations')} count={threads.data?.length}>
          <UnreadLine reads={[threads]} />
          {threads.isPending && <SkeletonContent label={t('readingThreads')} />}
          {threads.data?.length === 0 && <Nothing>{t('noConversation')}</Nothing>}
          {threads.data !== undefined && threads.data.length > 0 && <Rows>{threads.data.slice(0, 5).map(thread => {
            const role = thread.agent_role == null ? undefined : roleAppearance(catalog, thread.agent_role)
            return <li key={thread.id}>
              <Link to="/projects/$projectId/threads/$threadId" params={{ projectId, threadId: thread.id }} className={rowClass}>
                {role && <RoleIcon {...role} />}
                <span dir="auto" className="min-w-0 flex-1 truncate text-start text-sm font-medium">{thread.title}</span>
                <span className="shrink-0 text-xs text-muted-foreground">{role && names.name('role', role.role, role.label)}</span>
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
