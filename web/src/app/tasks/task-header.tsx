import { partOf, taskLabel } from '@/api/task-label'
import { planProgressQuery } from '@/api/workflows'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useEffect, useRef, useState } from 'react'
import { Check, Play } from 'lucide-react'
import { attemptFinishing, awaitingJudgment, heldBy, stoppedOnAdditionCap, type Need, type TaskRun } from '@/api/runs'
import { Button, buttonVariants } from '@/components/ui/button'
import { Dialog, DialogContent } from '@/components/ui/dialog'
import { ConfirmPanel } from '../confirm-panel'
import { StopExecutor } from '../conversation'
import { useMessages } from '@/i18n'
import { ErrorLine, RefusalReason } from '../error-line'
import { TaskName } from '../task-name'
import { progressState, taskState } from '../task-state'
import { TaskStateMark } from '../task-state-mark'
import { tasksMessages } from '../tasks-messages'
import { AttemptEnd } from './attempt-end'
import { ExecutorLimits } from './executor-limits'
import { BeforeDone } from './before-done'
import { DoneMark } from './done-mark'
import { MarkDone } from './mark-done'
import { useDecision } from './use-decision'
import { TaskWhere } from '@/app/works'

function needName(need: Need): string {
  return typeof need.task === 'number' ? taskLabel(need.task) : `${need.task.plan_id.slice(0, 8)} · ${taskLabel(need.task.task)}`
}

/** What a person sees of the task before any tab: where it is, what it waits on, and its three actions. */
export function TaskHeader({ projectId, workflowId, version, planTitle, planner, task, title, writes, run, error, busy,
  onStart, onStop, onDone, onReport }: {
  projectId: string
  workflowId: string
  version: number
  planTitle: string
  /** A Planner of ours wrote the plan, and so hears of its results. */
  planner: boolean
  task: number
  title: string
  /** What the task may write, as its plan version declares it. */
  writes: readonly string[]
  run: TaskRun
  error: Error | null
  busy: boolean
  onStart: (withoutSaved: boolean) => void
  onStop: (attemptId: string) => void
  onDone: (done: boolean, reason?: string) => void
  onReport: () => void
}) {
  const t = useMessages(tasksMessages)
  const handedBack = stoppedOnAdditionCap(run)
  const decision = useDecision({ workflowId, version, task, run, planner })
  // A finished try that nobody judged yet: the next one starts after that, or when it is sent back.
  const waits = awaitingJudgment(run)
  const held = heldBy(run.start)
  const marked = useRef(false)
  const undo = useRef<HTMLButtonElement>(null)
  // The button that was pressed goes with the mark: the keyboard goes to the one that undoes it, once that can be pressed.
  useEffect(() => {
    if (!marked.current || !run.done || busy) return
    marked.current = false
    if (document.activeElement === document.body) undo.current?.focus()
  }, [run.done, busy])
  const [skip, setSkip] = useState<string | null>(null)
  const conflict = JSON.stringify([run.latest?.id, run.start.clash])
  // Its parts are listed below with where each stands.
  const needs = run.needs.filter(need => typeof need.task !== 'number' || partOf(need.task)?.task !== task)
  // It runs no attempt of its own: its parts say where it stands, until its own checks or a done mark do.
  const divided = needs.length < run.needs.length && !run.done && run.closing?.state !== 'not_passed'
  const progress = useQuery({ ...planProgressQuery(workflowId, version), enabled: divided })
  const running = run.latest?.state === 'running'
  // Core numbers every start as a new attempt of the same task.
  const again = run.latest !== null && !run.done
  return (
    <header className="mx-auto w-full max-w-5xl px-4 pt-6 pb-4 sm:px-8">
      <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId }}
        className="text-xs text-muted-foreground hover:underline">{planTitle}</Link>
      <div className="mt-1 flex flex-wrap items-center gap-3">
        <h1 className="text-xl font-semibold tracking-tight"><TaskName task={task} title={title} /></h1>
        <TaskStateMark pill state={divided ? progressState(progress, task) : taskState({ done: run.done, attempt: run.latest?.state ?? null, handedBack,
          // A divided task has no attempt to check: it runs its own checks after its parts.
          checks: run.closing?.state ?? run.confirmation?.state,
          standsOver: run.stands_over, noLongerHolds: run.no_longer_holds })} />
        {decision.whose === 'planner' && <span className="text-xs text-muted-foreground">{t('headerWaitingJudgment')}</span>}
        {handedBack && <span className="text-xs text-muted-foreground">{t('headerStoppedCap')}</span>}
      </div>
      <AttemptEnd run={run} />
      <TaskWhere projectId={projectId} owner={{ kind: 'task', workflow_id: workflowId, version, task }} run={run} writes={writes}
        review={decision.workId === null} />
      {decision.whose === 'person' && <p className="mt-2 text-sm font-medium">{t(run.done ? 'headerNotIn' : 'headerYours')}</p>}
      {needs.length > 0 && (
        <ul aria-label={t('needsLabel')} className="mt-2 flex flex-wrap gap-2 text-xs text-muted-foreground">
          {needs.map((need) => (
            <li key={needName(need)} className="flex items-center gap-1 rounded-md border border-border bg-card px-2 py-0.5">
              {need.done && <Check aria-label={t('needDone')} className="size-3" />}
              <span>{needName(need)} <bdi>{need.title}</bdi></span>
            </li>
          ))}
        </ul>
      )}
      {!run.done && run.latest?.state === 'committed' &&
        <BeforeDone attempt={run.latest} confirmation={run.confirmation} onReport={onReport} />}
      <DoneMark run={run} projectId={projectId} workflowId={workflowId} busy={busy}
        onKeep={() => { onDone(true, run.done_reason ?? undefined) }} />
      <div className="mt-3 flex flex-wrap items-center gap-2">
        {decision.workId !== null && (
          <Link data-decide to="/projects/$projectId/works/$workId" params={{ projectId, workId: decision.workId }}
            className={buttonVariants({ size: 'lg', variant: decision.whose === 'person' ? 'default' : 'outline' })}>{t('headerDecide')}</Link>
        )}
        {running && run.latest !== null ? (
          <StopExecutor key={run.latest.id} task={task} busy={busy} stop={() => onStop(run.latest!.id)} />
        ) : !waits && (
          <Button size="lg" variant={decision.whose === 'person' ? 'outline' : 'default'} disabled={!run.start.allowed || busy} onClick={() => onStart(false)}><Play aria-hidden className="rtl:-scale-x-100" />{t(again ? 'headerTryAgain' : 'headerStart')}</Button>
        )}
        {!running && !waits && !run.start.allowed && run.start.code !== 'saved_clash' && run.start.reason !== null && (
          <span className="text-xs text-muted-foreground">
            {attemptFinishing(run) ? t('headerFinishing') : <RefusalReason code={run.start.code} reason={run.start.reason} held={held} />}
            {held !== null && run.start.code === 'overlap' && <>{' '}<Link className="text-accent-line hover:underline"
              to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task"
              params={{ projectId, workflowId: held.workflow_id, version: String(held.version), task: String(held.task) }}>
              {t(held.workflow_id === workflowId ? 'headerOpenHolder' : 'headerOpenHolderElsewhere', { task: taskLabel(held.task) })}</Link></>}
          </span>
        )}
        {run.done
          ? <Button ref={undo} size="lg" variant="outline" disabled={busy} onClick={() => { onDone(false) }}>{t('headerMarkNotDone')}</Button>
          : decision.workId === null && <MarkDone main={decision.whose === 'person'} busy={busy}
            onDone={reason => { marked.current = true; onDone(true, reason) }} />}
        {waits && <span className="text-xs text-muted-foreground">{t(decision.workId === null ? 'headerNextTry' : 'headerNextTryBack')}</span>}
      </div>
      {!running && !run.done && (run.start.allowed || run.start.code === 'saved_clash') && <ExecutorLimits writes={writes} />}
      {!running && run.start.code === 'saved_clash' && (
        <div className="mt-2 space-y-2 text-xs">
          <p className="font-medium">{t('headerClashIntro')}</p>
          <ul className="max-h-28 space-y-1 overflow-y-auto">{run.start.clash.map(file => <li key={file.path}>
            <bdi dir="ltr" className="break-all font-mono">{file.path}</bdi> · {t({
              changed: 'clashChanged', committed: 'clashCommitted', outside_writes: 'clashOutside',
            }[file.why] as 'clashChanged')}
          </li>)}</ul>
          <Button size="sm" variant="outline" disabled={busy} onClick={() => setSkip(conflict)}>{t('headerStartWithout')}</Button>
          <Dialog open={skip === conflict} onOpenChange={open => { if (!open) setSkip(null) }}>
            <DialogContent>
              <ConfirmPanel presentation={{ kind: 'dialog' }} question={t('confirmQuestion')}
                description={t('confirmDescription')}
                error={null} pending={busy} confirmLabel={t('headerStartWithout')}
                onConfirm={() => { setSkip(null); onStart(true) }} />
            </DialogContent>
          </Dialog>
        </div>
      )}
      {run.done && run.done_reason != null && <p dir="auto" aria-label={t('completionLabel')} className="mt-2 whitespace-pre-wrap break-words text-sm text-muted-foreground">{run.done_reason}</p>}
      {error !== null && <div className="mt-2"><ErrorLine error={error} /></div>}
    </header>
  )
}
