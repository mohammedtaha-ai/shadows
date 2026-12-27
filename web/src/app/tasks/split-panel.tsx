import { Rich, tr } from '@/i18n'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { Check, Split } from 'lucide-react'
import { useRef, useState } from 'react'
import { attemptFor, type Attempt as Command } from '@/api/command-id'
import { type ClosingRun, type TaskRun, closeSplit, invalidateRuns, unsplitTask } from '@/api/runs'
import { taskLabel } from '@/api/task-label'
import { type Plan, type PlanTask, invalidateWorkflows, planProgressQuery, savePlanAnswer } from '@/api/workflows'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent } from '@/components/ui/dialog'
import { ConfirmPanel } from '../confirm-panel'
import { ErrorLine } from '../error-line'
import { SplitDialog } from './split-dialog'

const CLOSING: Record<ClosingRun['state'], string> = {
  none: '', waiting: tr('tasks.shadowsRunsItsOwnChecksOnceEvery'),
  running: tr('tasks.itsPartsAreDoneShadowsIsRunning'),
  passed: tr('tasks.itsOwnChecksPassed'),
  not_passed: tr('tasks.itsPartsAreDoneButItsOwn'),
}

/** A divided task's parts and how it closes, and the way to divide one nothing has begun. */
export function SplitPanel({ projectId, plan, task, run }: {
  projectId: string; plan: Plan; task: PlanTask; run: TaskRun
}) {
  const [open, setOpen] = useState(false)
  const split = plan.splits?.find(s => s.task === task.number)
  const begun = run.done || run.latest?.state === 'running' || run.latest?.state === 'committed'
  const current = plan.state === 'Frozen' && plan.next === null && plan.plan_state === 'Active'
  if (task.part_of != null) {
    return <p className="mx-auto w-full max-w-5xl px-4 sm:px-8 pb-3 text-xs text-muted-foreground">
      <Rich text="tasks.onePartOf" parts={{ taskLink: <TaskLink projectId={projectId} plan={plan} task={task.part_of} /> }} />
    </p>
  }
  if (split === undefined && (begun || !current)) return null
  return (
    <section aria-label={tr('tasks.parts')} className="mx-auto w-full max-w-5xl px-4 sm:px-8 pb-4 text-sm">
      <div className="rounded-xl border border-border bg-card px-4 py-3">
      {split === undefined ? (
        <div className="flex flex-wrap items-center gap-3">
          <Button size="sm" variant="outline" onClick={() => setOpen(true)}><Split aria-hidden className="size-3.5" />{tr('tasks.split2')}</Button>
          <span className="text-xs text-muted-foreground">{tr('tasks.divideItIntoSmallerTasksThePlan')}</span>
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
    {taskLabel(task)} <span dir="auto">{plan.tasks.find(t => t.number === task)?.title}</span>
  </Link>
}

function Parts({ projectId, plan, task, parts, run, onSplitMore }: {
  projectId: string; plan: Plan; task: number; parts: number[]; run: TaskRun; onSplitMore?: () => void
}) {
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
    return row === undefined ? '' : row.done ? tr('tasks.partDone') : row.state === null ? tr('tasks.partNotStarted')
      : { running: tr('tasks.partRunning'), committed: tr('tasks.partCommitted'), stopped: tr('tasks.partStopped'), interrupted: tr('tasks.partInterrupted'), failed: tr('tasks.partFailed') }[row.state]
  }
  return <>
    <div className="flex flex-wrap items-center gap-2">
      <h3 className="me-auto text-sm font-semibold">{tr('tasks.itsParts')}</h3>
      {onSplitMore && <Button size="sm" variant="ghost" onClick={onSplitMore}>{tr('tasks.splitWhatIsLeft')}</Button>}
      {untouched && <Button size="sm" variant="ghost" onClick={() => setAsking(true)}>{tr('tasks.putBackTogether')}</Button>}
    </div>
    <ul className="mt-1 space-y-1">
      {parts.map(part => <li key={part} className="flex items-center gap-2">
        <TaskLink projectId={projectId} plan={plan} task={part} />
        <span className="flex items-center gap-1 text-xs text-muted-foreground">{word(part)}{rows.get(part)?.done === true && <Check aria-hidden className="size-3 text-success" />}</span>
      </li>)}
    </ul>
    {run.closing && <div className="mt-3 text-xs">
      <div className="flex flex-wrap items-center gap-2">
        <p className={run.closing.state === 'not_passed' ? 'text-warning' : 'text-muted-foreground'}>{CLOSING[run.closing.state]}</p>
        {run.closing.state === 'not_passed' && !run.done && <Button size="sm" variant="outline" disabled={again.isPending} onClick={() => again.mutate()}>{tr('tasks.runItsChecksAgain')}</Button>}
      </div>
      {run.closing.checks.filter(check => check.outcome !== null && check.outcome !== 'passed').map(check => <details key={check.id} className="mt-1">
        <summary className="cursor-pointer font-mono">{check.id} · {check.outcome?.replace('_', ' ')}</summary>
        <pre dir="ltr" className="mt-1 max-h-48 overflow-auto rounded bg-muted p-2 font-mono text-2xs whitespace-pre-wrap">{check.output || tr('tasks.itPrintedNothing')}</pre>
      </details>)}
    </div>}
    {again.error && <ErrorLine error={again.error} />}
    <Dialog open={asking} onOpenChange={setAsking}>
      <DialogContent>
        <ConfirmPanel presentation={{ kind: 'dialog' }} question={tr('tasks.putBackTogether2', { task: taskLabel(task) })}
          description={tr('tasks.itsPartsGoAwayAndItIs')}
          error={undo.error} pending={undo.isPending} confirmLabel={tr('tasks.putBackTogether')} onConfirm={() => undo.mutate()} />
      </DialogContent>
    </Dialog>
  </>
}
