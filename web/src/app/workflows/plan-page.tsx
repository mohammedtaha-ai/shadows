import { tr } from '@/i18n'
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
import { PlanBranchStrip } from '../branches/plan-strip'
import { ErrorLine } from '../error-line'
import { SpentLine } from '../spent-line'
import { ApproveBar } from './approve-bar'
import { TaskView } from './task-view'
import { RecheckControl, RecheckLine } from './recheck-control'
import { RecheckPanel } from './recheck-panel'
import { PlanGraph } from './plan-graph'
import { stateLabel } from './plan-state'
import { usePlan } from './use-plan'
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
  const plan = usePlan(workflowId)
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
        {plan.isError ? <ErrorLine error={plan.error} /> : <SkeletonContent label={tr('workflows.readingThePlan')} layout="graph" />}
      </div>
    )
  }
  const p = plan.data
  const task = p.tasks.find((t) => t.number === search.task)

  return (
    <div className="flex h-full min-h-0 flex-col bg-background">
      <Header plan={p} projectId={projectId} showPhases={showPhases}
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
          {tr('workflows.archivedReadOnly')}
        </p>
      ) : p.state === 'Frozen' ? (
        <p
          className="flex items-center gap-2 border-b border-border/80 bg-accent-softer/80 px-6 py-2 text-xs text-secondary-foreground"
        >
          <Lock className="size-3.5 text-accent-line" aria-hidden />
          {/* A frozen version is not edited in place: the first edit makes the next draft, later ones reuse it. */}
          {p.next == null ? tr('workflows.approvedEditing', { version: p.version, next: p.version + 1 })
            : tr('workflows.approvedHasNext', { version: p.version, next: p.version + 1 })}
        </p>
      ) : (
        <ApproveBar plan={p} />
      )}
      {plan.isError && (
        <div className="px-6 pt-2">
          <ErrorLine error={plan.error} />
        </div>
      )}
      {!opened && <PlanBranchStrip projectId={projectId} plan={p} archived={p.plan_state === 'Archived'} />}
      <nav aria-label={tr('workflows.tasks')} className="flex shrink-0 gap-1 overflow-x-auto border-b border-border px-4 py-1.5">
        {p.tasks.map(t => <Button key={t.id} size="sm" variant="ghost" title={t.title}
          ref={button => { if (button) taskButtons.current.set(t.number, button); else taskButtons.current.delete(t.number) }}
          aria-pressed={selected === t.number} onClick={() => open(t.number)}>{taskLabel(t.number)}</Button>)}
      </nav>
      <div className="relative min-h-0 flex-1">
        <div id="main-plan-graph" data-main-plan inert={opened} aria-hidden={opened || undefined}
          className={cn('absolute inset-0', opened && 'invisible pointer-events-none')}>
          {/* Keep the same canvas behind TaskView so closing it restores the
              person's graph state. Real resizes use the shared camera policy. */}
          <PlanGraph plan={p} focusTask={selected} showPhases={showPhases}
            initialViewport={savedViewport} onViewportChange={onViewportChange}
            onSelectTask={(t) => open(t.number)} onOpenTask={openForeign} />
        </div>
        {opened && <div className="absolute inset-0">
          {task ? <TaskView plan={p} task={task} onBack={back} onOpenTask={openForeign} />
            : <section role="alert" className="space-y-3 p-6">
              <p>{tr('workflows.taskUnavailable', { task: search.task === undefined ? '' : taskLabel(search.task) })}</p>
              <Button onClick={back}>{tr('workflows.backToPlan')}</Button>
            </section>}
        </div>}
      </div>
      {recheckOpen && <RecheckPanel workflowId={workflowId} onClose={() => { setRecheckOpen(false) }} />}
    </div>
  )
}

function Header({ plan, projectId, showPhases, onTogglePhases, recheckOpen, onToggleRecheck, onRecheckStarted }: {
  plan: Plan; projectId: string; showPhases: boolean; onTogglePhases?: () => void
  recheckOpen: boolean; onToggleRecheck: () => void; onRecheckStarted: () => void
}) {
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
      className="flex flex-wrap items-center justify-between gap-4 border-b border-accent-line/15 bg-background/85 px-6 py-3 backdrop-blur-xl"
    >
      <div className="flex min-w-0 items-center gap-3">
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
        <div className="flex items-center gap-2">
          {onTogglePhases && <Button variant="outline" size="sm" onClick={onTogglePhases}
            aria-pressed={showPhases} aria-controls="main-plan-graph">
            {showPhases ? tr('workflows.hidePhases') : tr('workflows.showPhases')}
          </Button>}
          <nav aria-label={tr('workflows.versions')} className="flex items-center gap-1 text-xs">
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
                {tr('workflows.versions')}
                <ChevronDown className="size-3" aria-hidden />
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end" className="w-48 shadow-lg">
                <DropdownMenuGroup>
                  <DropdownMenuLabel>{tr('workflows.versions')}</DropdownMenuLabel>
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
                      <span>v{v.version} · {v.state === 'Frozen' ? tr('workflows.approved') : tr('workflows.draft')}</span>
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
            {tr('workflows.continueThisPlan')}
          </Link>
          <RecheckControl workflowId={plan.id} onStarted={onRecheckStarted} />
          <Button
            variant="outline"
            size="sm"
            onClick={toggleArchive}
            disabled={archive.isPending || unarchive.isPending}
            className="text-xs shadow-2xs transition-all hover:bg-accent/40"
          >
            {isArchived ? tr('workflows.unarchive') : tr('workflows.archive')}
          </Button>
        </div>
      </div>
    </header>
  )
}

/** The outcomes this version serves and the parts it affects, as Core read them; each opens its editor. */
function DeliveryLinks({ plan, projectId }: { plan: Plan; projectId: string }) {
  const delivery = plan.delivery
  if (delivery == null || (delivery.outcomes.length === 0 && delivery.parts.length === 0)) return null
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-0.5 text-xs text-muted-foreground">
      {delivery.outcomes.length > 0 && (
        <span aria-label={tr('workflows.outcomesServed')}>
          {tr('workflows.serves')}{' '}
          {delivery.outcomes.map((o) => (
            <Link key={o.outcome_id} to="/projects/$projectId/workspace" params={{ projectId }}
              search={{ view: 'roadmap', outcome: o.outcome_id }} dir="auto" className="me-1.5 underline">{o.title}</Link>
          ))}
        </span>
      )}
      {delivery.parts.length > 0 && (
        <span aria-label={tr('workflows.partsAffected')}>
          {tr('workflows.affects')}{' '}
          {delivery.parts.map((part) => (
            <Link key={part.part_id} to="/projects/$projectId/galaxy" params={{ projectId }}
              search={{ view: '2d', in: `part:${part.part_id}`, node: `part:${part.part_id}` }} dir="auto" className="me-1.5 underline">{part.title}</Link>
          ))}
        </span>
      )}
    </div>
  )
}

/** Core's per-task progress: the count, a bar and one read-only mark per task that opens its page.
 * While the read is pending or fails the count shows "— done" and the error line says why. */
function PlanProgress({ plan, projectId }: { plan: Plan; projectId: string }) {
  const progress = useQuery(planProgressQuery(plan.id, plan.version))
  const usage = useQuery({ ...planUsageQuery(plan.id, plan.version), enabled: plan.state === 'Frozen' })
  const total = usage.data
  const rows = progress.data
  const count = plan.tasks.length
  const done = rows?.filter((t) => t.done).length
  return (
    <section aria-label={tr('workflows.planProgress')} className="min-w-52 space-y-1.5">
      <p className="text-xs tabular-nums">
        {tr('workflows.tasksDone2', { count, done: done ?? '—' })}
      </p>
      {total !== undefined && (total.total.tokens !== null || total.total.tool_calls !== null || total.unknown > 0) &&
        <div aria-label={tr('workflows.planUsage')}><SpentLine spent={total.total} partial={total.partial} unknown={total.unknown} /></div>}
      <div role="progressbar" aria-label={tr('workflows.tasksDone')} aria-valuemin={0} aria-valuemax={count}
        aria-valuenow={done ?? 0}
        className="h-1.5 w-full overflow-hidden rounded-full bg-muted ring-1 ring-accent-line/20">
        <div className="h-full bg-success"
          style={{ width: done === undefined || count === 0 ? '0%' : `${(done / count) * 100}%` }} />
      </div>
      <div className="flex flex-wrap gap-1">
        {plan.tasks.map((t) => {
          const row = rows?.find((r) => r.task === t.number)
          const mark = row === undefined ? null : row.done ? 'done' : row.state === 'running' ? 'running' : 'not started'
          return (
            <Link key={t.id} to="/projects/$projectId/workflows/$workflowId"
              params={{ projectId, workflowId: plan.id }} search={{ task: t.number, selected: t.number }}
              title={mark === null ? t.title : `${t.title} · ${{ done: tr('workflows.taskDone'), running: tr('workflows.taskRunning'), 'not started': tr('workflows.taskNotStarted') }[mark]}`} data-mark={mark ?? undefined}
              className={cn('rounded border px-1.5 py-0.5 font-mono text-2xs',
                mark === 'done' && 'border-success/40 bg-success/10 text-success',
                mark === 'running' && 'animate-pulse border-accent-line/50 bg-accent-line/10 text-accent-line',
                mark !== 'done' && mark !== 'running' && 'border-border text-faint-foreground')}>
              {taskLabel(t.number)}
            </Link>
          )
        })}
      </div>
      {progress.isError && <ErrorLine error={progress.error} />}
      {usage.isError && <ErrorLine error={usage.error} />}
    </section>
  )
}
