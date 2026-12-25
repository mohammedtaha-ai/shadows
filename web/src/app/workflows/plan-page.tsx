import { taskLabel } from '@/api/task-label'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link, getRouteApi } from '@tanstack/react-router'
import { cn } from 'cn'
import { Archive, ChevronDown, Layers, Lock } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import type { Viewport } from '@xyflow/react'
import { type PhaseEndpoint, type Plan, archivePlan, unarchivePlan } from '@/api/workflows'
import { planProgressQuery, planVersionsQuery, workflowsKey } from '@/api/workflows'
import { planUsageQuery } from '@/api/runs'
import { Button, buttonVariants } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { workflowsMessages } from './messages'
import { ReadLine } from '../read-line'
import { SpentLine } from '../spent-line'
import { TASK_STATE_LOOK, TONE_CLASS, progressState, useTaskStateWord } from '../task-state'
import { TaskStateIcon } from '../task-state-mark'
import { ApproveBar } from './approve-bar'
import { TaskView } from './task-view'
import { RecheckControl, RecheckLine } from './recheck-control'
import { RecheckPanel } from './recheck-panel'
import type { TaskStates } from './phase-layout'
import { PlanGraph } from './plan-graph'
import { PlanStanding } from './plan-standing'
import { useStateLabel } from './plan-state'
import { usePlan } from './use-plan'
import { useTaskStates } from './use-task-states'
import { VersionLine } from './version-line'

const route = getRouteApi('/projects/$projectId/workflows/$workflowId')

/** The route's component. Keyed by version, so moving to the next one
 * closes the task the last one had open. */
export function PlanPage() {
  const { projectId, workflowId } = route.useParams()
  const [viewports, setViewports] = useState(() => new Map<string, Viewport>())
  return <PlanView key={workflowId} projectId={projectId} workflowId={workflowId}
    savedViewport={viewports.get(workflowId)}
    onViewportChange={viewport => { setViewports(previous => new Map(previous).set(workflowId, viewport)) }} />
}

function PlanView({ projectId, workflowId, savedViewport, onViewportChange }: {
  projectId: string; workflowId: string; savedViewport?: Viewport; onViewportChange: (viewport: Viewport) => void
}) {
  const t = useMessages(workflowsMessages)
  const plan = usePlan(workflowId)
  const states = useTaskStates(plan.data)
  const search = route.useSearch()
  const navigate = route.useNavigate()
  const selected = search.selected ?? search.task
  const showPhases = search.phases === true
  const opened = search.task !== undefined || search.invalidTask === true
  const [recheckOpen, setRecheckOpen] = useState(false)
  const taskButtons = useRef(new Map<number, HTMLButtonElement>())
  const wasOpen = useRef(opened)
  useEffect(() => {
    if (wasOpen.current && !opened && selected !== undefined) taskButtons.current.get(selected)?.focus()
    wasOpen.current = opened
  }, [opened, selected])
  const back = () => { void navigate({ search: previous => ({ ...previous,
    task: undefined, invalidTask: undefined, selected }) }) }
  const open = (task: number) => { void navigate({ search: previous => ({ ...previous,
    task, selected: task, invalidTask: undefined }) }) }
  const openForeign = (endpoint: PhaseEndpoint) => { void navigate({
    to: '/projects/$projectId/workflows/$workflowId',
    params: { projectId, workflowId: endpoint.workflow_id },
    search: { task: endpoint.task, selected: endpoint.task, phases: showPhases || undefined },
  }) }

  if (plan.data === undefined) {
    return (
      <div className="p-6 text-sm text-faint-foreground">
        {plan.isError ? <ReadLine read={plan} unread={t('planUnread')} /> : <SkeletonContent label={t('planReading')} layout="graph" />}
      </div>
    )
  }
  const p = plan.data
  const task = p.tasks.find((item) => item.number === search.task)

  return (
    <div className="flex h-full min-h-0 flex-col bg-background">
      <Header plan={p} projectId={projectId} states={states} showPhases={showPhases}
        recheckOpen={recheckOpen} onToggleRecheck={() => { setRecheckOpen(open => !open) }}
        onRecheckStarted={() => { setRecheckOpen(true) }}
        onTogglePhases={opened ? undefined : () => { void navigate({ replace: true,
          search: previous => ({ ...previous, phases: showPhases ? undefined : true }),
        }) }} />
      {p.plan_state === 'Archived' ? (
        <p
          className="flex items-center gap-2 border-b border-accent-line/15 bg-accent-line/10 px-6 py-2 text-xs text-secondary-foreground"
        >
          <Archive className="size-3.5 text-accent-line" aria-hidden />
          {t('archivedReadOnly')}
        </p>
      ) : p.state === 'Frozen' ? (
        <p
          className="flex items-center gap-2 border-b border-border/80 bg-accent-softer/80 px-6 py-2 text-xs text-secondary-foreground"
        >
          <Lock className="size-3.5 text-accent-line" aria-hidden />
          {/* A frozen version is not edited in place: the first edit makes the next draft, later ones reuse it. */}
          {t(p.next == null ? 'frozenCreatesDraft' : 'frozenNext', { version: p.version, next: p.version + 1 })}
        </p>
      ) : (
        <ApproveBar plan={p} />
      )}
      {plan.isError && (
        <div className="px-6 pt-2">
          <ReadLine read={plan} />
        </div>
      )}
      <nav aria-label={t('tasksNav')} className="flex shrink-0 gap-1 overflow-x-auto border-b border-border px-4 py-1.5">
        {p.tasks.map(item => <Button key={item.id} size="sm" variant="ghost" title={item.title}
          ref={button => { if (button) taskButtons.current.set(item.number, button); else taskButtons.current.delete(item.number) }}
          aria-pressed={selected === item.number} onClick={() => open(item.number)}>{taskLabel(item.number)}</Button>)}
      </nav>
      <div className="relative min-h-0 flex-1">
        <div id="main-plan-graph" data-main-plan inert={opened} aria-hidden={opened || undefined}
          className={cn('absolute inset-0', opened && 'invisible pointer-events-none')}>
          {/* Keep the same canvas behind TaskView so closing it restores the
              person's graph state. Real resizes use the shared camera policy. */}
          <PlanGraph plan={p} focusTask={selected} states={states} showPhases={showPhases}
            initialViewport={savedViewport} onViewportChange={onViewportChange}
            onSelectTask={(selectedTask) => open(selectedTask.number)} onOpenTask={openForeign} />
        </div>
        {opened && <div className="absolute inset-0">
          {task ? <TaskView plan={p} task={task} states={states} onBack={back} onOpenTask={openForeign} />
            : <section role="alert" className="space-y-3 p-6">
              <p>{search.task === undefined ? t('taskUnavailable') : t('taskUnavailableNamed', { task: taskLabel(search.task) })}</p>
              <Button onClick={back}>{t('backToPlan')}</Button>
            </section>}
        </div>}
      </div>
      {recheckOpen && <RecheckPanel workflowId={workflowId} onClose={() => { setRecheckOpen(false) }} />}
    </div>
  )
}

function Header({ plan, projectId, states, showPhases, onTogglePhases, recheckOpen, onToggleRecheck, onRecheckStarted }: {
  plan: Plan; projectId: string; states: TaskStates | undefined; showPhases: boolean; onTogglePhases?: () => void
  recheckOpen: boolean; onToggleRecheck: () => void; onRecheckStarted: () => void
}) {
  const t = useMessages(workflowsMessages)
  const stateLabel = useStateLabel()
  const queryClient = useQueryClient()
  const { data: planVersions } = useQuery(planVersionsQuery(plan.plan_id))
  const isArchived = plan.plan_state === 'Archived' || planVersions?.state === 'Archived'

  const archive = useMutation({
    mutationFn: (commandId: string) => archivePlan(plan.plan_id, commandId),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: workflowsKey })
    },
  })

  const unarchive = useMutation({
    mutationFn: (commandId: string) => unarchivePlan(plan.plan_id, commandId),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: workflowsKey })
    },
  })

  const toggleArchive = () => {
    archive.reset()
    unarchive.reset()
    const commandId = crypto.randomUUID()
    if (isArchived) {
      unarchive.mutate(commandId)
    } else {
      archive.mutate(commandId)
    }
  }
  const error = archive.error ?? unarchive.error

  return (
    <header
      className="flex flex-wrap items-center justify-between gap-4 border-b border-accent-line/15 bg-background/85 px-6 py-3 backdrop-blur-xl max-sm:gap-3 max-sm:px-4"
    >
      <div className="flex min-w-0 items-center gap-3 max-sm:w-full">
        <div
          className="flex size-8 shrink-0 items-center justify-center rounded-lg border border-accent-line/35 bg-accent-line/15"
        >
          <Layers aria-hidden className="size-4 text-accent-line" />
        </div>
        <div className="min-w-0 space-y-1">
          <div className="flex items-center gap-2">
            <h1 dir="auto" className="truncate text-sm font-semibold">
              {plan.title}
            </h1>
            <span
              className={cn(
                'rounded-md px-2 py-0.5 text-xs font-medium transition-colors',
                plan.state === 'Frozen'
                  ? 'border border-success/30 bg-success/10 text-success'
                  : 'border border-accent-line/25 bg-accent-line/10 text-accent-line',
              )}
            >
              {stateLabel(plan)}
            </span>
          </div>
          <PlanStanding plan={plan} projectId={projectId} states={states} />
          <VersionLine
            version={plan.version}
            writtenBy={plan.written_by}
            changeReason={plan.change_reason}
            projectId={projectId}
          />
          <DeliveryLinks plan={plan} projectId={projectId} />
          {error !== null && <ErrorLine error={error} />}
        </div>
      </div>
      <div className="flex flex-wrap items-center gap-4">
        <div className="space-y-1.5">
          <PlanProgress plan={plan} projectId={projectId} />
          <RecheckLine workflowId={plan.id} open={recheckOpen} onToggle={onToggleRecheck} />
        </div>
        <div className="flex items-center gap-2 max-sm:flex-wrap">
          {onTogglePhases && <Button variant="outline" size="sm" onClick={onTogglePhases}
            aria-pressed={showPhases} aria-controls="main-plan-graph">
            {showPhases ? t('hidePhases') : t('showPhases')}
          </Button>}
          <nav aria-label={t('versions')} className="flex items-center gap-1 text-xs">
            <DropdownMenu>
              <DropdownMenuTrigger
                render={
                  <Button
                    variant="outline"
                    size="sm"
                    className="gap-1 text-xs shadow-2xs transition-all hover:bg-accent/40"
                  />
                }
              >
                {t('versions')}
                <ChevronDown className="size-3" aria-hidden />
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end" className="w-48 shadow-lg">
                <DropdownMenuGroup>
                  <DropdownMenuLabel>{t('versions')}</DropdownMenuLabel>
                  {planVersions?.versions.map((v) => (
                    <DropdownMenuItem
                      key={v.workflow_id}
                      render={
                        <Link
                          to="/projects/$projectId/workflows/$workflowId"
                          params={{ projectId, workflowId: v.workflow_id }}
                        />
                      }
                      className={cn(v.workflow_id === plan.id && 'font-medium bg-accent')}
                    >
                      <span>{t('versionOption', { version: v.version, state: v.state === 'Frozen' ? t('wordApproved') : t('wordDraft') })}</span>
                    </DropdownMenuItem>
                  ))}
                </DropdownMenuGroup>
              </DropdownMenuContent>
            </DropdownMenu>
          </nav>
          <Link
            to="/projects/$projectId/new"
            params={{ projectId }}
            search={{ plan: plan.plan_id }}
            className={buttonVariants({
              variant: 'outline',
              size: 'sm',
              className: 'text-xs shadow-2xs transition-all hover:bg-accent/40',
            })}
          >
            {t('continuePlan')}
          </Link>
          <RecheckControl workflowId={plan.id} onStarted={onRecheckStarted} />
          <Button
            variant="outline"
            size="sm"
            onClick={toggleArchive}
            disabled={archive.isPending || unarchive.isPending}
            className="text-xs shadow-2xs transition-all hover:bg-accent/40"
          >
            {isArchived ? t('unarchive') : t('archive')}
          </Button>
        </div>
      </div>
    </header>
  )
}

/** The outcomes this version serves and the parts it affects, as Core read them; each opens its editor. */
function DeliveryLinks({ plan, projectId }: { plan: Plan; projectId: string }) {
  const t = useMessages(workflowsMessages)
  const delivery = plan.delivery
  if (delivery == null || (delivery.outcomes.length === 0 && delivery.parts.length === 0)) return null
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-0.5 text-xs text-muted-foreground">
      {delivery.outcomes.length > 0 && (
        <span aria-label={t('outcomesServed')}>
          {t('serves')}{' '}
          {delivery.outcomes.map((o) => (
            <Link key={o.outcome_id} to="/projects/$projectId/workspace" params={{ projectId }}
              search={{ view: 'roadmap', outcome: o.outcome_id }} dir="auto" className="me-1.5 underline">{o.title}</Link>
          ))}
        </span>
      )}
      {delivery.parts.length > 0 && (
        <span aria-label={t('partsAffected')}>
          {t('affects')}{' '}
          {delivery.parts.map((part) => (
            <Link key={part.part_id} to="/projects/$projectId/workspace" params={{ projectId }}
              search={{ view: 'map', part: part.part_id }} dir="auto" className="me-1.5 underline">{part.title}</Link>
          ))}
        </span>
      )}
    </div>
  )
}

/** Core's per-task progress: the count, a bar and one read-only mark per task that opens its page.
 * With no answer the count shows "— done", no mark says how its task stands, and a line says whether the
 * progress is still being read or could not be. */
function PlanProgress({ plan, projectId }: { plan: Plan; projectId: string }) {
  const t = useMessages(workflowsMessages)
  const word = useTaskStateWord()
  const progress = useQuery(planProgressQuery(plan.id, plan.version))
  const usage = useQuery({ ...planUsageQuery(plan.id, plan.version), enabled: plan.state === 'Frozen' })
  const total = usage.data
  const rows = progress.data
  const count = plan.tasks.length
  const done = rows?.filter((t) => t.done).length
  // The bar is green only as far as the done marks hold.
  const holds = plan.tasks.filter(item => progressState(progress, item.number) === 'done').length
  const share = (n: number) => `${count === 0 ? 0 : (n / count) * 100}%`
  return (
    <section aria-label={t('progressLabel')} className="min-w-52 space-y-1.5">
      <p className="text-xs tabular-nums">
        {t(count === 1 ? 'progressOne' : 'progressMany', { count, done: done ?? '—' })}
      </p>
      <div role="progressbar" aria-label={t('tasksDone')} aria-valuemin={0} aria-valuemax={count}
        aria-valuenow={done}
        className="flex h-1.5 w-full overflow-hidden rounded-full bg-muted ring-1 ring-accent-line/20">
        <div className="h-full bg-success" style={{ width: share(holds) }} />
        <div className="h-full bg-muted-foreground/60" style={{ width: share((done ?? holds) - holds) }} />
      </div>
      <div className="flex flex-wrap gap-1">
        {plan.tasks.map((item) => {
          const state = progressState(progress, item.number)
          const tone = TONE_CLASS[TASK_STATE_LOOK[state].tone]
          const label = taskLabel(item.number)
          return (
            <Link key={item.id} to="/projects/$projectId/workflows/$workflowId"
              params={{ projectId, workflowId: plan.id }} search={{ task: item.number, selected: item.number }}
              aria-label={`${label} · ${item.title} · ${word(state)}`} title={`${item.title} · ${word(state)}`} data-mark={state}
              className={cn('inline-flex items-center gap-1 rounded border px-1.5 py-0.5 font-mono text-2xs', tone.text, tone.pill)}>
              <TaskStateIcon state={state} className="size-3" />{label}
            </Link>
          )
        })}
      </div>
      <ReadLine read={progress} reading={t('progressReading')} unread={t('progressUnread')} />
      {total !== undefined && (total.total.tokens !== null || total.total.tool_calls !== null || total.unknown > 0) &&
        <details className="max-w-96 text-xs text-muted-foreground">
          <summary className="w-fit cursor-pointer rounded outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring">{t('usage')}</summary>
          <div aria-label={t('usageLabel')} className="mt-1"><SpentLine spent={total.total} partial={total.partial} unknown={total.unknown} /></div>
        </details>}
      <ReadLine read={usage} unread={t('usageUnread')} />
    </section>
  )
}
