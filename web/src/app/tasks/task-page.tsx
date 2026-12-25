import { taskLabel } from '@/api/task-label'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useQuery } from '@tanstack/react-query'
import { getRouteApi, useLocation } from '@tanstack/react-router'
import { useState } from 'react'
import { refusedByClash, workCareQuery } from '@/api/runs'
import { planQuery } from '@/api/workflows'
import { TaskWaits } from '@/app/conversation'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { ReadLine } from '../read-line'
import { tasksMessages } from '../tasks-messages'
import { AttemptFiles, SavedAttempts } from './attempt-files'
import { DetailsTab } from './details-tab'
import { DiffTab } from './diff-tab'
import { ExecutorSettings } from './executor-settings'
import { ReportTab } from './report-tab'
import { RunTab } from './run-tab'
import { SplitPanel } from './split-panel'
import { TaskCare } from './task-care'
import { taskCareMessages } from './task-care-messages'
import { TaskHeader } from './task-header'
import { useTaskRun } from './use-task-run'

const route = getRouteApi('/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task')
const TABS = ['Details', 'Run', 'Diff', 'Report'] as const
const TAB_KEYS = { Details: 'tabDetails', Run: 'tabRun', Diff: 'tabDiff', Report: 'tabReport' } as const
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
  const t = useMessages(tasksMessages)
  const tCare = useMessages(taskCareMessages)
  const plan = useQuery(planQuery(workflowId))
  const { run, attempts, start, stop, done, executor, tier } = useTaskRun(workflowId, version, taskNumber)
  const work = useQuery(workCareQuery(workflowId, version, taskNumber))
  // A link to one attempt's report (`#attempt-<id>`) opens the Report tab.
  const hash = useLocation({ select: (l) => l.hash })
  const [tab, setTab] = useState<Tab>(hash.replace(/^#/, '').startsWith('attempt-') ? 'Report' : 'Details')

  const [selected, setSelected] = useState<string | null>(null)
  const failure = run.error ?? plan.error
  if (run.data === undefined || plan.data === undefined) {
    return (
      <div className="p-6 text-sm text-faint-foreground">
        {failure !== null ? <div className="space-y-1"><p>{t('taskUnread')}</p><ErrorLine error={failure} /></div>
          : <SkeletonContent label={t('taskLoading')} layout="detail" />}
      </div>
    )
  }
  const planTask = plan.data.tasks.find((t) => t.number === taskNumber)
  if (planTask === undefined) return <div className="p-6 text-sm text-faint-foreground">{t('taskMissing', { task: taskLabel(taskNumber) })}</div>
  const care = plan.data.tiers?.find(one => one.task === taskNumber)
  const latest = run.data.latest
  const history = (attempts.data ?? []).filter(item => item.id !== latest?.id)
  const all = latest ? [latest, ...history] : history
  const active = all.find(item => item.id === selected) ?? latest
  // The clash block says it and goes when the clash does; the refused Start would stay behind it.
  const startError = refusedByClash(start.error) ? null : start.error
  const actionError = startError ?? stop.error ?? done.error
  const busy = start.isPending || stop.isPending || done.isPending || executor.isPending

  return (
    <div className="flex h-full min-h-0 flex-col bg-background">
      <TaskHeader projectId={projectId} workflowId={workflowId} version={version} planTitle={plan.data.title} task={taskNumber}
        planner={plan.data.written_by.kind === 'planner'}
        title={planTask.title} writes={planTask.writes} run={run.data} error={actionError} busy={busy}
        onStart={(withoutSaved) => { start.mutate(withoutSaved) }} onStop={(id) => { stop.mutate(id) }}
        onDone={(value, reason) => { done.mutate({ done: value, reason }) }}
        onReport={() => { setSelected(null); setTab('Report') }} />
      {care !== undefined && (!run.data.done || work.data?.raised_from != null) && <div className="mx-auto w-full max-w-5xl space-y-1 px-4 pb-3 sm:px-8">
        <TaskCare care={care} work={work.data} pending={tier.isPending} error={tier.error}
          choose={plan.data.plan_state === 'Active' && !run.data.done ? chosen => { tier.mutate(chosen) } : undefined} />
        <ReadLine read={work} unread={tCare('unread')} narrow />
      </div>}
      <div className="mx-auto w-full max-w-5xl px-4 pb-3 empty:hidden sm:px-8">
        <ReadLine read={run} reading={t('taskLoading')} unread={t('taskUnread')} />
      </div>
      {!run.data.done && <div className="mx-auto w-full max-w-5xl empty:hidden sm:px-2"><TaskWaits projectId={projectId} claude={run.data.executor?.harness !== 'codex'} /></div>}
      <SplitPanel projectId={projectId} plan={plan.data} task={planTask} run={run.data} />
      <SavedAttempts attempts={all} onOpen={id => { setSelected(id); setTab('Run') }} />
      <div className="border-b border-border"><div role="tablist" className="mx-auto w-full max-w-5xl px-4 sm:px-8 flex gap-1">
        {TABS.map((name) => (
          <button key={name} type="button" role="tab" aria-selected={tab === name}
            onClick={() => { setSelected(null); setTab(name) }}
            className={`border-b-2 px-3 py-2 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset ${tab === name ? 'border-accent-line font-semibold' : 'border-transparent text-muted-foreground hover:text-foreground'}`}>
            {t(TAB_KEYS[name])}
          </button>
        ))}
      </div></div>
      <div role="tabpanel" className="min-h-0 flex-1 overflow-y-auto">
        {tab === 'Details' && <DetailsTab task={planTask} projectId={projectId} delivery={plan.data.delivery} executor={<ExecutorSettings saved={run.data.executor}
          pending={executor.isPending} error={executor.error} save={executor.mutateAsync} />} />}
        {tab === 'Run' && <>
          {active && <AttemptFiles key={'files-' + active.id} attempt={active} attempts={all} select={setSelected} />}
          <RunTab key={'thread-' + active?.id} attempt={active} projectId={projectId} />
        </>}
        {tab === 'Diff' && <DiffTab attempt={run.data.latest} />}
        {tab === 'Report' && <>
          <div className="px-6 pt-4 empty:hidden">
            <ReadLine read={attempts} reading={t('attemptsReading')} unread={t('attemptsUnread')} />
          </div>
          {attempts.data !== undefined && <ReportTab attempts={attempts.data} workflowId={workflowId}
            version={version} task={taskNumber} />}
        </>}
      </div>
    </div>
  )
}
