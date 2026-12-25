// A related plan's task, including broken dependencies and navigation.

import { taskLabel } from '@/api/task-label'
import { Handle, type NodeProps, Position } from '@xyflow/react'
import { Link } from '@tanstack/react-router'
import { useQuery } from '@tanstack/react-query'
import { planProgressQuery, type LinkedTask } from '@/api/workflows'
import type { LinkedNode, MissingNode } from './linked-layout'
import { useMessages } from '@/i18n'
import { progressState } from '../task-state'
import { TaskStateMark } from '../task-state-mark'
import { workflowsMessages } from './messages'

export function MissingTaskNodeView({ data }: NodeProps<MissingNode>) {
  const t = useMessages(workflowsMessages)
  return <div className="box-border h-full w-full rounded-lg border border-destructive bg-card px-3 py-2.5">
    <p className="text-[11px] text-destructive">{t('linkedUnavailableTask', { task: taskLabel(data.number) })}</p>
    <p dir={data.defaultReason ? undefined : 'auto'} role="note" className="mt-2 text-xs text-destructive">{data.defaultReason ? t('taskMissingFromVersion', { task: taskLabel(data.number) }) : data.reason}</p>
    <Handle type="target" position={Position.Left} isConnectable={false} className="opacity-0" />
    <Handle type="source" position={Position.Right} isConnectable={false} className="opacity-0" />
  </div>
}

export function LinkedNodeView({ data }: NodeProps<LinkedNode>) {
  const t = useMessages(workflowsMessages)
  const { view, foreign } = data
  const number = view.task?.number ?? (view.incoming ? view.link.task :
    typeof view.link.after === 'number' ? view.link.after : view.link.after.task)
  const content = <>
    {foreign && <p dir="auto" className="h-4 truncate text-[11px] text-faint-foreground">{view.project_name ?? t('linkedUnavailableProject')}</p>}
    <p dir="auto" className="h-4 truncate text-[11px] text-accent-line">{view.plan_title ?? t('linkedUnavailablePlan')} · {taskLabel(number)}</p>
    <p dir="auto" className="mt-1 truncate text-sm font-medium">{view.task?.title ?? taskLabel(number)}</p>
    <p dir="auto" className="mt-1 line-clamp-2 h-8 text-xs text-muted-foreground">{view.task?.goal}</p>
    <p data-task-status className="mt-1 text-[11px] text-faint-foreground"><LinkedStatus view={view} number={number} />{view.version ? ` · v${view.version}` : ''}</p>
    {view.broken && <p dir="auto" role="note" className="mt-1 line-clamp-3 text-xs text-destructive">{view.broken}</p>}
    <Handle type="target" position={Position.Left} isConnectable={false} className="opacity-0" />
    <Handle type="source" position={Position.Right} isConnectable={false} className="opacity-0" />
  </>
  const className = `box-border block h-full w-full rounded-lg border bg-card px-3 py-2.5 ${foreign ? 'border-dashed' : ''} ${view.broken ? 'border-destructive' : 'border-border'}`
  return view.project_id && view.workflow_id ? <Link to="/projects/$projectId/workflows/$workflowId"
    params={{ projectId: view.project_id, workflowId: view.workflow_id }}
    aria-label={t('linkedOpen', { plan: view.plan_title ?? t('linkedRelatedPlan'), task: taskLabel(number) })} className={className}>{content}</Link> :
    <div className={className}>{content}</div>
}

/** What Runs says of the linked task in the exact version on the card. The plan's task preview
 * says only what the plan holds, so an approved task never reads as Pending once it is done.
 * Cards of one version share one progress read. */
function LinkedStatus({ view, number }: { view: LinkedTask; number: number }) {
  const t = useMessages(workflowsMessages)
  const approved = view.state === 'Frozen' && !view.broken && view.workflow_id != null && view.version != null
  const progress = useQuery({ ...planProgressQuery(view.workflow_id ?? '', view.version ?? 0), enabled: approved })
  if (view.state === 'Draft') return t('wordDraft')
  if (!approved) return t('statusUnavailable')
  return <TaskStateMark state={progressState(progress, number)} className="gap-1 text-[11px]" />
}
