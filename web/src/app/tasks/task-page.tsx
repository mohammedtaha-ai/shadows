import { SkeletonContent } from '@/components/ui/skeleton'
import { useQuery } from '@tanstack/react-query'
import { getRouteApi, useLocation } from '@tanstack/react-router'
import { useState } from 'react'
import { planQuery } from '@/api/workflows'
import { ErrorLine } from '../error-line'
import { DetailsTab } from './details-tab'
import { DiffTab } from './diff-tab'
import { ExecutorSettings } from './executor-settings'
import { ReportTab } from './report-tab'
import { RunTab } from './run-tab'
import { TaskHeader } from './task-header'
import { useTaskRun } from './use-task-run'

const route = getRouteApi('/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task')
const TABS = ['Details', 'Run', 'Diff', 'Report'] as const
type Tab = (typeof TABS)[number]

/** The route's component: one task of one plan version, to run and to read. */
export function TaskPage() {
  const { projectId, workflowId, version, task } = route.useParams()
  return <TaskView key={`${workflowId}:${version}:${task}`} projectId={projectId} workflowId={workflowId}
    version={Number(version)} taskNumber={Number(task)} />
}

function TaskView({ projectId, workflowId, version, taskNumber }: {
  projectId: string; workflowId: string; version: number; taskNumber: number
}) {
  const plan = useQuery(planQuery(workflowId))
  const { run, attempts, start, stop, done, executor } = useTaskRun(workflowId, version, taskNumber)
  // A link to one attempt's report (`#attempt-<id>`) opens the Report tab.
  const hash = useLocation({ select: (l) => l.hash })
  const [tab, setTab] = useState<Tab>(hash.replace(/^#/, '').startsWith('attempt-') ? 'Report' : 'Details')

  const failure = run.error ?? plan.error
  if (run.data === undefined || plan.data === undefined) {
    return (
      <div className="p-6 text-sm text-faint-foreground">
        {failure !== null ? <ErrorLine error={failure} /> : <SkeletonContent label="Reading the task…" layout="detail" />}
      </div>
    )
  }
  const planTask = plan.data.tasks.find((t) => t.number === taskNumber)
  if (planTask === undefined) return <div className="p-6 text-sm text-faint-foreground">This plan has no T{taskNumber}.</div>
  const actionError = start.error ?? stop.error ?? done.error
  const busy = start.isPending || stop.isPending || done.isPending || executor.isPending

  return (
    <div className="flex h-full min-h-0 flex-col bg-background">
      <TaskHeader projectId={projectId} workflowId={workflowId} planTitle={plan.data.title} task={taskNumber}
        title={planTask.title} run={run.data} error={actionError} busy={busy}
        onStart={(withoutSaved) => { start.mutate(withoutSaved) }} onStop={(id) => { stop.mutate(id) }}
        onDone={(value, reason) => { done.mutate({ done: value, reason }) }} />
      {(attempts.data?.length ? attempts.data : run.data.latest ? [run.data.latest] : []).map(item => {
        const save = item.saved
        if (!save) return null
        const count = save.files.length
        const files = count + (count === 1 ? ' file' : ' files')
        const failed = save.files.every(file => file.state === 'left')
        const label = save.restored_at ? files + ' put back' : save.skipped ? files + ' kept aside'
          : failed ? files + ' left in folder' : 'Saved: ' + files
        return <details key={item.id} className="border-b border-border px-6 py-2 text-xs">
          <summary className="cursor-pointer">Attempt {item.number} · {label}</summary>
          {save.skipped && <p>Read a saved file with <code dir="ltr">git show refs/shadows/saved/{item.id}:./&lt;path&gt;</code></p>}
          {!save.skipped && !save.restored_at && !failed && <p>Put back when you start T{taskNumber} again.</p>}
          {save.files.map(file => <p key={file.path} dir="ltr">{file.path} · {file.state}</p>)}
        </details>
      })}
      <div role="tablist" className="flex gap-1 border-b border-border px-6">
        {TABS.map((name) => (
          <button key={name} type="button" role="tab" aria-selected={tab === name}
            onClick={() => { setTab(name) }}
            className={`px-3 py-2 text-sm ${tab === name ? 'border-b-2 border-accent-line font-semibold' : 'text-muted-foreground'}`}>
            {name}
          </button>
        ))}
      </div>
      <div role="tabpanel" className="min-h-0 flex-1 overflow-y-auto">
        {tab === 'Details' && <DetailsTab task={planTask} projectId={projectId} delivery={plan.data.delivery} executor={<ExecutorSettings saved={run.data.executor}
          pending={executor.isPending} error={executor.error} save={executor.mutateAsync} />} />}
        {tab === 'Run' && <RunTab attempt={run.data.latest} projectId={projectId} />}
        {tab === 'Diff' && <DiffTab attempt={run.data.latest} />}
        {tab === 'Report' && <ReportTab attempts={attempts.data ?? []} workflowId={workflowId}
          version={version} task={taskNumber} />}
      </div>
    </div>
  )
}
