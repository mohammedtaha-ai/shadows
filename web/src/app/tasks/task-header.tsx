import { partOf, taskLabel } from '@/api/task-label'
import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { Check, CircleCheck } from 'lucide-react'
import { attemptFinishing, awaitingJudgment,stoppedOnAdditionCap, type Need, type TaskRun } from '@/api/runs'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent } from '@/components/ui/dialog'
import { ConfirmPanel } from '../confirm-panel'
import { StopExecutor } from '../conversation'
import { ErrorLine } from '../error-line'
import { attemptLabel } from './use-task-run'

function needName(need: Need): string {
  return typeof need.task === 'number' ? taskLabel(need.task) : `${need.task.plan_id.slice(0, 8)} · ${taskLabel(need.task.task)}`
}

/** What a person sees of the task before any tab: where it is, what it waits on, and its three actions. */
export function TaskHeader({ projectId, workflowId, planTitle, task, title, run, error, busy,
  onStart, onStop, onDone }: {
  projectId: string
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
    <header className="border-b border-border px-6 py-4">
      <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId }}
        className="text-xs text-faint-foreground hover:underline">{planTitle}</Link>
      <div className="mt-1 flex flex-wrap items-center gap-3">
        <h1 dir="auto" className="text-lg font-semibold">{taskLabel(task)} · {title}</h1>
        <span className="rounded bg-accent-line/15 px-1.5 py-0.5 text-2xs text-accent-line">
          {attemptLabel(run.latest)}
        </span>
        {awaitingJudgment(run) && (
          <span className="rounded bg-muted px-1.5 py-0.5 text-2xs text-muted-foreground">
            Waiting for the Planner's judgment
          </span>
        )}
        {stoppedOnAdditionCap(run) && (
          <span className="rounded bg-muted px-1.5 py-0.5 text-2xs text-muted-foreground">
            Stopped after the Planner's third addition; back to you
          </span>
        )}
        {run.done && <span className="inline-flex items-center gap-1.5 rounded-full border border-success/35 bg-success/15 px-2.5 py-1 text-xs font-semibold text-success">
          <CircleCheck aria-hidden className="size-3.5" />Done
        </span>}
      </div>
      {run.author_waiting && (
        <p className="mt-2 text-xs text-muted-foreground">
          <span className="font-medium text-foreground">Result waits for its external author</span>
          {" "}It is judged when the agent that wrote this plan waits again.
        </p>
      )}
      {needs.length > 0 && (
        <ul aria-label="Needs" className="mt-2 flex flex-wrap gap-2 text-xs text-muted-foreground">
          {needs.map((need) => (
            <li key={needName(need)} className="flex items-center gap-1 rounded border border-border px-1.5 py-0.5">
              {need.done && <Check aria-label="done" className="size-3" />}
              <span>{needName(need)} {need.title}</span>
            </li>
          ))}
        </ul>
      )}
      <div className="mt-3 flex flex-wrap items-center gap-2">
        {running && run.latest !== null ? (
          <StopExecutor key={run.latest.id} task={task} busy={busy} stop={() => onStop(run.latest!.id)} />
        ) : (
          <Button size="sm" disabled={!run.start.allowed || busy} onClick={() => onStart(false)}>Start</Button>
        )}
        {!running && !run.start.allowed && run.start.code !== 'saved_clash' && run.start.reason !== null && (
          <span dir="auto" className="text-xs text-muted-foreground">
            {attemptFinishing(run) ? 'The attempt is finishing and its files are being set aside.' : run.start.reason}
          </span>
        )}
        <Button size="sm" variant="outline" disabled={busy} onClick={() => { onDone(!run.done, run.done ? undefined : reason || undefined) }}>
          {run.done ? 'Mark not done' : 'Mark done'}
        </Button>
      </div>
      {!running && run.start.code === 'saved_clash' && (
        <div className="mt-2 space-y-2 text-xs">
          <p className="font-medium">Resolve these conflicts to restore the saved files, or start without them.</p>
          <ul className="max-h-28 space-y-1 overflow-y-auto">{run.start.clash.map(file => <li key={file.path}>
            <bdi className="break-all font-mono">{file.path}</bdi> · {{
              changed: 'Changed in the folder', committed: 'Committed since the save',
              outside_writes: 'Outside this version’s files',
            }[file.why]}
          </li>)}</ul>
          <Button size="sm" variant="outline" disabled={busy} onClick={() => setSkip(conflict)}>Start without them</Button>
          <Dialog open={skip === conflict} onOpenChange={open => { if (!open) setSkip(null) }}>
            <DialogContent>
              <ConfirmPanel presentation={{ kind: 'dialog' }} question="Start without the saved files?"
                description="The executor starts from the files as they are now. The saved files are kept aside."
                error={null} pending={busy} confirmLabel="Start without them"
                onConfirm={() => { setSkip(null); onStart(true) }} />
            </DialogContent>
          </Dialog>
        </div>
      )}
      {!run.done && <label className="mt-3 block max-w-xl space-y-1 text-xs text-muted-foreground">
        <span>Completion reason (optional; explain any checks you accept after review)</span>
        <textarea aria-label="Completion reason" value={reason} onChange={(e) => setReason(e.target.value)} disabled={busy}
          rows={2} className="w-full resize-y rounded-md border border-border bg-background px-3 py-2 text-foreground" />
      </label>}
      {run.done && run.done_reason != null && <p dir="auto" aria-label="Completion reason" className="mt-2 whitespace-pre-wrap break-words text-sm text-muted-foreground">{run.done_reason}</p>}
      {error !== null && <div className="mt-2"><ErrorLine error={error} /></div>}
    </header>
  )
}
