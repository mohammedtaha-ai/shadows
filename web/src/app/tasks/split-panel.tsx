import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { Check, Split } from 'lucide-react'
import { useRef, useState } from 'react'
import { attemptFor, type Attempt as Command } from '@/api/command-id'
import { type AttemptState, type CheckOutcome, type ClosingRun, type TaskRun, closeSplit, invalidateRuns, unsplitTask } from '@/api/runs'
import { taskLabel } from '@/api/task-label'
import { type Plan, type PlanTask, invalidateWorkflows, planProgressQuery, savePlanAnswer } from '@/api/workflows'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent } from '@/components/ui/dialog'
import { ConfirmPanel } from '../confirm-panel'
import { ErrorLine } from '../error-line'
import { SplitDialog } from './split-dialog'
import { useMessages } from '@/i18n'
import { tasksMessages } from '../tasks-messages'

const OUTCOME_KEYS = {
  passed: 'outcomePassed', failed: 'outcomeFailed', timed_out: 'outcomeTimedOut',
  inconclusive: 'outcomeInconclusive', not_run: 'outcomeNotRun',
} as const satisfies Record<CheckOutcome, string>
const CLOSING = {
  waiting: 'closingWaiting', running: 'closingRunning', passed: 'closingPassed', not_passed: 'closingNotPassed',
} as const satisfies Record<Exclude<ClosingRun['state'], 'none'>, string>
const PART_STATES = {
  running: 'stateRunning', committed: 'stateCommitted', stopped: 'stateStopped', interrupted: 'stateInterrupted', failed: 'stateFailed',
} as const satisfies Record<AttemptState, string>

/** A divided task's parts and how it closes, and the way to divide one nothing has begun. */
export function SplitPanel({ projectId, plan, task, run }: {
  projectId: string; plan: Plan; task: PlanTask; run: TaskRun
}) {
  const t = useMessages(tasksMessages)
  const [open, setOpen] = useState(false)
  const split = plan.splits?.find(s => s.task === task.number)
  const begun = run.done || run.latest?.state === 'running' || run.latest?.state === 'committed'
  const current = plan.state === 'Frozen' && plan.next === null && plan.plan_state === 'Active'
  if (task.part_of != null) {
    return <p className="mx-auto w-full max-w-5xl px-4 sm:px-8 pb-3 text-xs text-muted-foreground">
      {t('onePartOf')} <TaskLink projectId={projectId} plan={plan} task={task.part_of} />
    </p>
  }
  if (split === undefined && (begun || !current)) return null
  return (
    <section aria-label={t('parts')} className="mx-auto w-full max-w-5xl px-4 sm:px-8 pb-4 text-sm">
      <div className="rounded-xl border border-border bg-card px-4 py-3">
      {split === undefined ? (
        <div className="flex flex-wrap items-center gap-3">
          <Button size="sm" variant="outline" onClick={() => setOpen(true)}><Split aria-hidden className="size-3.5" />{t('split')}</Button>
          <span className="text-xs text-muted-foreground">{t('splitOffer')}</span>
        </div>
      ) : <Parts projectId={projectId} plan={plan} task={task.number} parts={split.parts} run={run}
        onSplitMore={current && !begun ? () => setOpen(true) : undefined} />}
      </div>
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent className="flex max-h-[85vh] w-full max-w-3xl flex-col sm:max-w-3xl">
          {open && <SplitDialog plan={plan} task={task} onDone={() => setOpen(false)} />}
        </DialogContent>
      </Dialog>
    </section>
  )
}

function TaskLink({ projectId, plan, task }: { projectId: string; plan: Plan; task: number }) {
  return <Link to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task" className="text-accent-line hover:underline"
    params={{ projectId, workflowId: plan.id, version: String(plan.version), task: String(task) }}>
    {taskLabel(task)} <span dir="auto">{plan.tasks.find(entry => entry.number === task)?.title}</span>
  </Link>
}

function Parts({ projectId, plan, task, parts, run, onSplitMore }: {
  projectId: string; plan: Plan; task: number; parts: number[]; run: TaskRun; onSplitMore?: () => void
}) {
  const t = useMessages(tasksMessages)
  const client = useQueryClient()
  const progress = useQuery(planProgressQuery(plan.id, plan.version))
  const [asking, setAsking] = useState(false)
  const command = useRef<Command | null>(null)
  const undo = useMutation({
    mutationFn: () => {
      command.current = attemptFor(command.current, { undo: task })
      return unsplitTask(plan.id, plan.version, task, command.current.commandId)
    },
    onSuccess: async answer => { command.current = null; setAsking(false); await savePlanAnswer(client, answer) },
    onSettled: () => { invalidateWorkflows(client); invalidateRuns(client) },
  })
  const again = useMutation({
    mutationFn: () => closeSplit(plan.id, plan.version, task), onSettled: () => { invalidateRuns(client) },
  })
  const rows = new Map(progress.data?.map(row => [row.task, row]))
  const untouched = parts.every(part => { const row = rows.get(part); return row !== undefined && !row.done && row.state === null })
  const word = (part: number) => {
    const row = rows.get(part)
    return row === undefined ? '' : row.done ? t('partDone') : row.state === null ? t('partNotStarted') : t(PART_STATES[row.state])
  }
  return <>
    <div className="flex flex-wrap items-center gap-2">
      <h3 className="me-auto text-sm font-semibold">{t('itsParts')}</h3>
      {onSplitMore && <Button size="sm" variant="ghost" onClick={onSplitMore}>{t('splitRest')}</Button>}
      {untouched && <Button size="sm" variant="ghost" onClick={() => setAsking(true)}>{t('putBack')}</Button>}
    </div>
    <ul className="mt-1 space-y-1">
      {parts.map(part => <li key={part} className="flex items-center gap-2">
        <TaskLink projectId={projectId} plan={plan} task={part} />
        <span className="flex items-center gap-1 text-xs text-muted-foreground">{word(part)}{rows.get(part)?.done === true && <Check aria-hidden className="size-3 text-success" />}</span>
      </li>)}
    </ul>
    {run.closing && <div className="mt-3 text-xs">
      <div className="flex flex-wrap items-center gap-2">
        <p className={run.closing.state === 'not_passed' ? 'text-warning' : 'text-muted-foreground'}>{run.closing.state !== 'none' && t(CLOSING[run.closing.state])}</p>
        {run.closing.state === 'not_passed' && !run.done && <Button size="sm" variant="outline" disabled={again.isPending} onClick={() => again.mutate()}>{t('checksAgain')}</Button>}
      </div>
      {run.closing.checks.filter(check => check.outcome !== null && check.outcome !== 'passed').map(check => <details key={check.id} className="mt-1">
        <summary className="cursor-pointer font-mono">{check.id} · {check.outcome !== null && t(OUTCOME_KEYS[check.outcome])}</summary>
        <pre dir="ltr" className="mt-1 max-h-48 overflow-auto rounded bg-muted p-2 font-mono text-2xs whitespace-pre-wrap">{check.output || t('printedNothing')}</pre>
      </details>)}
    </div>}
    {again.error && <ErrorLine error={again.error} />}
    <Dialog open={asking} onOpenChange={setAsking}>
      <DialogContent>
        <ConfirmPanel presentation={{ kind: 'dialog' }} question={t('putBackQuestion', { task: taskLabel(task) })}
          description={t('putBackAbout')}
          error={undo.error} pending={undo.isPending} confirmLabel={t('putBack')} onConfirm={() => undo.mutate()} />
      </DialogContent>
    </Dialog>
  </>
}
