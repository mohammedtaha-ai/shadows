import { Rich, formatDate, tr } from '@/i18n'
import { plainModel } from '@/api/model-groups'
import { useLocation } from '@tanstack/react-router'
import { useQuery } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'
import { ChevronDown, GitCommitHorizontal } from 'lucide-react'
import { type Attempt, type AttemptUsage, planUsageQuery } from '@/api/runs'
import { ErrorLine } from '../error-line'
import { SpentLine } from '../spent-line'
import { BriefPanel } from './brief-panel'
import { ConflictPanel } from './conflict-panel'
import { ChecksPanel } from './checks-panel'
import { attemptLabel } from './use-task-run'

function attemptTime(value: string): string {
  const at = new Date(value)
  return Number.isNaN(at.getTime()) ? value : formatDate(at, { dateStyle: 'medium', timeStyle: 'short' })
}

function AttemptEntry({ a, linked, usage }: { a: Attempt; linked: boolean; usage?: AttemptUsage }) {
  const [open, setOpen] = useState(linked)
  const ref = useRef<HTMLLIElement>(null)
  const detailsId = `attempt-${a.id}-details`
  useEffect(() => { if (linked) ref.current?.scrollIntoView?.() }, [linked])
  return (
    <li ref={ref} id={`attempt-${a.id}`} className="overflow-hidden rounded-xl border border-border bg-card/40">
      <button type="button" aria-expanded={open} aria-controls={detailsId}
        aria-label={open ? tr('tasks.hideDetailsForAttempt', { number: a.number }) : tr('tasks.showDetailsForAttempt', { number: a.number })}
        onClick={() => { setOpen(!open) }}
        className="flex w-full cursor-pointer flex-wrap items-center justify-between gap-4 rounded-t-xl bg-muted/30 px-4 py-3 text-start transition-colors hover:bg-muted/60 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring">
        <span className="flex flex-wrap items-center gap-x-3 gap-y-2">
          <span className="text-sm font-semibold text-foreground">{tr('tasks.attempt3', { number: a.number })}</span>
          <span className="rounded-full border border-accent-line/25 bg-accent-line/10 px-2 py-0.5 text-xs font-medium text-accent-line">{attemptLabel(a)}</span>
          <span className="text-xs text-muted-foreground"><Rich text="tasks.model" values={{ model: plainModel(a.model) }} parts={{ span: <span className="font-mono text-foreground" /> }} /></span>
        </span>
        <span className="inline-flex shrink-0 items-center gap-2 rounded-lg border border-border bg-background/60 px-3 py-1.5 text-xs font-medium text-foreground">
          {open ? tr('tasks.hideDetails') : tr('tasks.showDetails')}
          <ChevronDown aria-hidden className={`size-4 ${open ? 'rotate-180' : ''}`} />
        </span>
      </button>
      <div className="space-y-3 border-t border-border px-4 py-4 text-sm leading-relaxed">
      <p className="text-xs text-muted-foreground">
        {a.origin === 'checks' ? tr('tasks.returnedByChecks') : a.addition === null ? tr('tasks.beganFromStart') : tr('tasks.carriedOnWithThePlannersAddition')}
      </p>
      {usage !== undefined && <SpentLine spent={usage.spent} work={usage.work_seconds}
        checkWait={usage.check_wait_seconds} check={usage.check_seconds} partial={usage.partial} />}
      {a.addition !== null && (
        <p dir="auto" aria-label={a.origin === 'checks' ? tr('tasks.checkReturn') : tr('tasks.plannersAddition')} className="mt-1 whitespace-pre-wrap break-words">{a.addition}</p>
      )}
      <div className="flex flex-wrap gap-x-5 gap-y-1 text-xs text-muted-foreground">
        <span><Rich text="tasks.started" values={{ started_at: attemptTime(a.started_at) }} parts={{ time: <time dateTime={a.started_at} title={a.started_at} /> }} /></span>
        {a.ended_at !== null && <span><Rich text="tasks.ended" values={{ ended_at: attemptTime(a.ended_at) }} parts={{ time: <time dateTime={a.ended_at} title={a.ended_at} /> }} /></span>}
      </div>
      {a.commit !== null && <div className="flex items-start gap-2 text-xs text-muted-foreground">
        <GitCommitHorizontal aria-hidden className="mt-0.5 size-4 shrink-0" />
        <span><Rich text="tasks.commit" values={{ commit: a.commit }} parts={{ code: <code className="break-all text-foreground" /> }} /></span>
      </div>}
      {a.report !== null && (
        <div className="space-y-2">
          <h3 className="text-xs font-semibold text-muted-foreground">{tr('tasks.executorReport')}</h3>
          <p dir="auto" aria-label={tr('tasks.executorReport')} className="whitespace-pre-wrap break-words">{a.report}</p>
        </div>
      )}
      {a.reason !== null && <p dir="auto" className="text-destructive-foreground">{a.reason}</p>}
      {a.state === 'committed' && <ChecksPanel attemptId={a.id} projectId={a.project_id} />}
      <div id={detailsId} role="region" aria-label={tr('tasks.detailsForAttempt', { number: a.number })} hidden={!open}>
        {open && <div className="space-y-4 border-t border-border pt-4">
          <h3 className="text-sm font-semibold">{tr('tasks.contextContractDetails')}</h3>
          <BriefPanel attemptId={a.id} />
          <ConflictPanel attemptId={a.id} />
        </div>}
      </div>
      </div>
    </li>
  )
}

/** Each attempt, newest first: its state, model, times, commit, the executor's report and reason; open one to read
 * the context it received and any contract conflict it reported. */
export function ReportTab({ attempts, workflowId, version, task }: {
  attempts: readonly Attempt[]; workflowId: string; version: number; task: number
}) {
  const hash = useLocation({ select: (l) => l.hash }).replace(/^#/, '')
  const usage = useQuery({ ...planUsageQuery(workflowId, version), enabled: attempts.length > 0 })
  const taskUsage = usage.data?.tasks.find((row) => row.task === task)?.attempts
  if (attempts.length === 0) return <p className="px-6 py-4 text-sm text-faint-foreground">{tr('tasks.noAttemptsYet')}</p>
  return <>
    {usage.error !== null && <div className="px-6 pt-4"><ErrorLine error={usage.error} /></div>}
    <ol aria-label={tr('tasks.attempts')} className="space-y-2 px-6 py-4 text-xs">
      {attempts.map((a) => <AttemptEntry key={a.id} a={a} linked={hash === `attempt-${a.id}`}
        usage={taskUsage?.find((row) => row.attempt_id === a.id)} />)}
    </ol>
  </>
}
