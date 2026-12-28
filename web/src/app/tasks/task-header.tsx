import { Rich, tr, said } from '@/i18n'
import { partOf, taskLabel } from '@/api/task-label'
import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { cn } from 'cn'
import { Check, CircleCheck, GitMerge, Play } from 'lucide-react'
import { attemptFinishing, awaitingJudgment,stoppedOnAdditionCap, type Need, type TaskRun } from '@/api/runs'
import type { LinkedTask } from '@/api/workflows'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent } from '@/components/ui/dialog'
import { fieldClass } from '@/components/ui/input'
import { ConfirmPanel } from '../confirm-panel'
import { StopExecutor } from '../conversation'
import { ErrorLine } from '../error-line'
import { attemptLabel } from './use-task-run'

function needName(need: Need): string {
  return typeof need.task === 'number' ? taskLabel(need.task) : `${need.task.plan_id.slice(0, 8)} · ${taskLabel(need.task.task)}`
}

/** A needed task that is done, its work still on a branch: the task here waits for the merge, asked for on its plan's page. */
function WaitsForMerge({ need, projectId, workflowId, linked }: { need: Need; projectId: string; workflowId: string; linked: LinkedTask[] }) {
  const needed = need.task
  const other = typeof needed === 'number' ? null
    : linked.find(one => one.plan_id === needed.plan_id)
  const target = typeof needed === 'number' ? { projectId, workflowId }
    : other?.workflow_id != null ? { projectId: other.project_id ?? projectId, workflowId: other.workflow_id } : null
  const waited = taskLabel(typeof needed === 'number' ? needed : needed.task)
  const words = other?.plan_title == null ? tr('tasks.waitsForMerge', { task: waited })
    : <Rich text="tasks.waitsForMergeOf" values={{ task: waited, plan: other.plan_title }} parts={{ bdi: <bdi /> }} />
  return (
    <li className="flex items-center gap-1.5 rounded-md border border-warning/35 bg-warning/10 px-2 py-0.5 text-warning">
      <GitMerge aria-hidden className="size-3 shrink-0" />
      {target === null ? <span>{words}</span> : <Link to="/projects/$projectId/workflows/$workflowId" params={target}
        title={need.waits_for_merge ?? undefined} className="underline underline-offset-2">{words}</Link>}
    </li>
  )
}

/** What a person sees of the task before any tab: where it is, what it waits on, and its three actions. */
export function TaskHeader({ projectId, workflowId, planTitle, task, title, run, error, busy,
  onStart, onStop, onDone, linked = [] }: {
  projectId: string
  linked?: LinkedTask[]
  workflowId: string
  planTitle: string
  task: number
  title: string
  run: TaskRun
  error: Error | null
  busy: boolean
  onStart: (withoutSaved: boolean) => void
  onStop: (attemptId: string) => void
  onDone: (done: boolean, reason?: string) => void
}) {
  const [reason, setReason] = useState('')
  const [skip, setSkip] = useState<string | null>(null)
  const conflict = JSON.stringify([run.latest?.id, run.start.clash])
  // Its parts are listed below with where each stands.
  const needs = run.needs.filter(need => typeof need.task !== 'number' || partOf(need.task)?.task !== task)
  const running = run.latest?.state === 'running'
  return (
    <header className="mx-auto w-full max-w-5xl px-4 pt-6 pb-4 sm:px-8">
      <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId }}
        className="text-xs text-muted-foreground hover:underline">{planTitle}</Link>
      <div className="mt-1 flex flex-wrap items-center gap-3">
        <h1 dir="auto" className="text-xl font-semibold tracking-tight">{taskLabel(task)} · {title}</h1>
        <span className="rounded-full bg-accent px-2.5 py-0.5 text-2xs font-semibold text-accent-foreground">
          {attemptLabel(run.latest)}
        </span>
        {awaitingJudgment(run) && (
          <span className="rounded-full bg-muted px-2.5 py-0.5 text-2xs text-muted-foreground">
            {tr('tasks.waitingForThePlannersJudgment')}
          </span>
        )}
        {stoppedOnAdditionCap(run) && (
          <span className="rounded-full bg-muted px-2.5 py-0.5 text-2xs text-muted-foreground">
            {tr('tasks.stoppedAfterThePlannersThirdAdditionBack')}
          </span>
        )}
        {run.done && <span className="inline-flex items-center gap-1.5 rounded-full border border-success/35 bg-success/15 px-2.5 py-1 text-xs font-semibold text-success">
          <CircleCheck aria-hidden className="size-3.5" />{tr('tasks.done')}
        </span>}
      </div>
      {run.author_waiting && (
        <p className="mt-2 text-xs text-muted-foreground">
          <Rich text="tasks.resultWaitsForItsExternalAuthorIt" parts={{ span: <span className="font-medium text-foreground" /> }} />
        </p>
      )}
      {needs.length > 0 && (
        <ul aria-label={tr('tasks.needs')} className="mt-2 flex flex-wrap gap-2 text-xs text-muted-foreground">
          {needs.map((need) => need.waits_for_merge != null ? (
            <WaitsForMerge key={needName(need)} need={need} projectId={projectId} workflowId={workflowId} linked={linked} />
          ) : (
            <li key={needName(need)} className="flex items-center gap-1 rounded-md border border-border bg-card px-2 py-0.5">
              {need.done && <Check aria-label={tr('tasks.isDone')} className="size-3" />}
              <span>{needName(need)} {need.title}</span>
            </li>
          ))}
        </ul>
      )}
      <div className="mt-3 flex flex-wrap items-center gap-2">
        {running && run.latest !== null ? (
          <StopExecutor key={run.latest.id} task={task} busy={busy} stop={() => onStop(run.latest!.id)} />
        ) : (
          <Button size="lg" disabled={!run.start.allowed || busy} onClick={() => onStart(false)}><Play aria-hidden />{tr('tasks.start')}</Button>
        )}
        {!running && !run.start.allowed && run.start.code !== 'saved_clash' && run.start.code !== 'waits_for_merge' && run.start.reason !== null && (
          <span dir="auto" className="text-xs text-muted-foreground">
            {attemptFinishing(run) ? tr('tasks.theAttemptIsFinishingAndItsFiles') : said(run.start.reason)}
          </span>
        )}
        <Button size="lg" variant="outline" disabled={busy} onClick={() => { onDone(!run.done, run.done ? undefined : reason || undefined) }}>
          {run.done ? tr('tasks.markNotDone') : tr('tasks.markDone')}
        </Button>
      </div>
      {!running && run.start.code === 'saved_clash' && (
        <div className="mt-2 space-y-2 text-xs">
          <p className="font-medium">{tr('tasks.resolveTheseConflictsToRestoreTheSaved')}</p>
          <ul className="max-h-28 space-y-1 overflow-y-auto">{run.start.clash.map(file => <li key={file.path}>
            <bdi className="break-all font-mono">{file.path}</bdi> · {{
              changed: tr('tasks.changedInTheFolder'), committed: tr('tasks.committedSinceTheSave'),
              outside_writes: tr('tasks.outsideThisVersionsFiles'),
            }[file.why]}
          </li>)}</ul>
          <Button size="sm" variant="outline" disabled={busy} onClick={() => setSkip(conflict)}>{tr('tasks.startWithoutThem')}</Button>
          <Dialog open={skip === conflict} onOpenChange={open => { if (!open) setSkip(null) }}>
            <DialogContent>
              <ConfirmPanel presentation={{ kind: 'dialog' }} question={tr('tasks.startWithoutTheSavedFiles')}
                description={tr('tasks.theExecutorStartsFromTheFilesAs')}
                error={null} pending={busy} confirmLabel={tr('tasks.startWithoutThem')}
                onConfirm={() => { setSkip(null); onStart(true) }} />
            </DialogContent>
          </Dialog>
        </div>
      )}
      {!run.done && <textarea aria-label={tr('tasks.completionReason')} value={reason} onChange={(e) => setReason(e.target.value)} disabled={busy}
        dir="auto" rows={1} placeholder={tr('tasks.completionReasonOptionalWhatYouAcceptAfter')}
        className={cn(fieldClass, 'mt-3 block max-w-xl resize-y text-xs')} />}
      {run.done && run.done_reason != null && <p dir="auto" aria-label={tr('tasks.completionReason')} className="mt-2 whitespace-pre-wrap break-words text-sm text-muted-foreground">{run.done_reason}</p>}
      {error !== null && <div className="mt-2"><ErrorLine error={error} /></div>}
    </header>
  )
}
