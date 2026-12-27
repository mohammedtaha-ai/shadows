// One job: a project at a glance: its stage, what it needs from the person, what runs, and its latest work.
import { tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { Link, getRouteApi } from '@tanstack/react-router'
import { ArrowRight, MessageSquarePlus, Workflow } from 'lucide-react'
import { stageQuery, visionQuery, waitingQuery } from '@/api/design'
import { conversationRolesQuery, roleAppearance } from '@/api/conversation-roles'
import { projectsQuery } from '@/api/projects'
import { projectExecutionsQuery } from '@/api/runs'
import { threadsQuery } from '@/api/threads'
import { plansQuery } from '@/api/workflows'
import { workKey } from '@/app/home/feed'
import { ExecutionRow, WaitingRow, WorkRow } from '@/app/home/rows'
import { Nothing, Rows, Section, rowClass } from '@/app/home/section'
import { stateLabel } from '@/app/workflows/plan-state'
import { buttonVariants } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { IntakeStatus } from '../intake/status'
import { RoleIcon } from '../role-icon'
import { PlanProgressBar } from './plan-progress'
import { StageTrack } from './stage-track'

const route = getRouteApi('/projects/$projectId')

export function ProjectOverview() {
  const { projectId } = route.useParams()
  const projects = useQuery(projectsQuery)
  const project = projects.data?.find(entry => entry.id === projectId)
  const stage = useQuery(stageQuery(projectId))
  const purpose = useQuery(visionQuery(projectId)).data?.content.purpose[0]
  const waiting = useQuery(waitingQuery(projectId))
  const executions = useQuery(projectExecutionsQuery(projectId))
  const plans = useQuery(plansQuery(projectId))
  const threads = useQuery(threadsQuery(projectId))
  const { data: catalog } = useQuery(conversationRolesQuery(projectId))
  if (project === undefined) return <div className="p-8">
    {projects.error !== null ? <ErrorLine error={projects.error} /> : projects.isPending
      ? <SkeletonContent label={tr('project.openingTheProject')} layout="detail" /> : <p className="text-sm text-muted-foreground">{tr('project.thisProjectIsNotHereAnyMore')}</p>}
  </div>
  const items = waiting.data?.items ?? []
  const work = waiting.data?.work ?? []
  const shownRuns = [...executions.data ?? []].sort((a, b) => Number(b.state === 'running') - Number(a.state === 'running')).slice(0, 4)
  return (
    <div className="flex-1 overflow-y-auto">
      <div className="mx-auto max-w-4xl space-y-8 px-4 py-6 sm:px-8 sm:py-8">
        <header className="flex flex-wrap items-start justify-between gap-4">
          <div className="min-w-0 flex-1 basis-72 space-y-1">
            <h1 className="text-2xl font-semibold tracking-tight"><bdi>{project.name}</bdi></h1>
            {purpose !== undefined && <p dir="auto" className="max-w-2xl text-left text-sm text-muted-foreground">{purpose.text}</p>}
          </div>
          <Link to="/projects/$projectId/new" params={{ projectId }} className={buttonVariants()}>
            <MessageSquarePlus aria-hidden />{tr('project.talkToThePlanner')}
          </Link>
        </header>
        <IntakeStatus projectId={projectId} />
        {stage.error !== null && <ErrorLine error={stage.error} />}
        {stage.data !== undefined && <StageTrack projectId={projectId} stage={stage.data.stage} missing={stage.data.missing} />}

        {items.length + work.length > 0 && <Section title={tr('project.needsYou')} count={items.length + work.length}>
          <Rows>{items.slice(0, 5).map(item => <WaitingRow key={`${item.kind}:${item.id}`} of={{ project, item }} />)}
            {work.slice(0, 5).map(item => <WorkRow key={workKey(item)} of={{ project, item }} />)}</Rows>
        </Section>}

        <Section title={tr('project.plans')} count={plans.data?.length} aside={<More projectId={projectId} view="plans" />}>
          {plans.error !== null && <ErrorLine error={plans.error} />}
          {plans.isPending && <SkeletonContent label={tr('project.readingThePlans')} />}
          {plans.data?.length === 0 && <Nothing>{tr('project.noPlanYetThePlannerWritesOne')}</Nothing>}
          {plans.data !== undefined && plans.data.length > 0 && <Rows>{plans.data.slice(0, 4).map(plan => (
            <li key={plan.id}>
              <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: plan.id }} className={rowClass}>
                <Workflow aria-hidden className="size-4 shrink-0 text-muted-foreground" />
                <span className="min-w-0 flex-1">
                  <span dir="auto" className="block truncate text-left text-sm font-medium">{plan.title}</span>
                  <span className="block text-xs text-muted-foreground">{stateLabel(plan)}</span>
                </span>
                <PlanProgressBar plan={plan} />
              </Link>
            </li>
          ))}</Rows>}
        </Section>

        {shownRuns.length > 0 && <Section title={tr('project.executors')}>
          <Rows>{shownRuns.map(item => <ExecutionRow key={item.id} of={{ project, item }} />)}</Rows>
        </Section>}

        <Section title={tr('project.conversations')} count={threads.data?.length}>
          {threads.error !== null && <ErrorLine error={threads.error} />}
          {threads.data?.length === 0 && <Nothing>{tr('project.noConversationYetTellThePlannerWhat')}</Nothing>}
          {threads.data !== undefined && threads.data.length > 0 && <Rows>{threads.data.slice(0, 5).map(thread => {
            const role = thread.agent_role == null ? undefined : roleAppearance(catalog, thread.agent_role)
            return <li key={thread.id}>
              <Link to="/projects/$projectId/threads/$threadId" params={{ projectId, threadId: thread.id }} className={rowClass}>
                {role && <RoleIcon {...role} />}
                <span dir="auto" className="min-w-0 flex-1 truncate text-left text-sm font-medium">{thread.title}</span>
                <span className="shrink-0 text-xs text-muted-foreground">{role?.label}</span>
              </Link>
            </li>
          })}</Rows>}
        </Section>
      </div>
    </div>
  )
}

function More({ projectId, view }: { projectId: string; view: 'plans' }) {
  return <Link to="/projects/$projectId/workspace" params={{ projectId }} search={{ view }}
    className="inline-flex items-center gap-1 text-muted-foreground hover:text-foreground">{tr('project.allPlans')}<ArrowRight aria-hidden className="size-3.5" /></Link>
}
