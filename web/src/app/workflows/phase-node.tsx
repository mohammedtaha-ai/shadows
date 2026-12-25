import { taskLabel } from '@/api/task-label'
import { Handle, type Node, type NodeProps, Position } from '@xyflow/react'
import { cn } from 'cn'
import type { Phase, PhaseEndpoint, PlanTask } from '@/api/workflows'
import { TaskName } from '../task-name'
import type { TaskState } from '../task-state'
import { TaskStateMark } from '../task-state-mark'
import { useMessages } from '@/i18n'
import { workflowsMessages } from './messages'

export interface PhaseData extends Record<string, unknown> {
  endpoint?: PhaseEndpoint
  phase?: Phase
  foreign: boolean
  broken?: string
  /** `broken` is only the client's own default, so the screen words it in its language. */
  unavailable?: boolean
}
export type PhaseNode = Node<PhaseData, 'phase'>
export interface TaskGroupData extends Record<string, unknown> { task: PlanTask; focused?: boolean; state?: TaskState }
export type TaskGroupNode = Node<TaskGroupData, 'task_group'>
export type BoundaryNode = Node<{ task: number; event: 'start' | 'complete' }, 'boundary'>

export function TaskGroupView({ data, selected }: NodeProps<TaskGroupNode>) {
  return <div data-task-frame={`t${data.task.number}`}
    className={cn('h-full w-full rounded-2xl border border-accent-line/25 bg-accent-line/5',
      (selected || data.focused) && 'ring-2 ring-accent-line')}>
    {/* A frame is often wider than the view, so its state stands by its name, not at its far end. */}
    <div className="absolute start-3 end-3 top-2 flex items-center gap-3 text-xs font-semibold">
      <TaskName task={data.task.number} title={data.task.title} clip />
      {data.state !== undefined && <span dir="auto" className="flex shrink-0"><TaskStateMark state={data.state} /></span>}
    </div>
    {/* Keep the stable task id connectable while React Flow swaps its edge set.
        Expanded links themselves use the separate start/completion children. */}
    <Handle type="target" position={Position.Left} isConnectable={false} className="opacity-0" />
    <Handle type="source" position={Position.Right} isConnectable={false} className="opacity-0" />
  </div>
}

export function BoundaryNodeView({ data }: NodeProps<BoundaryNode>) {
  const t = useMessages(workflowsMessages)
  return <div className="flex h-full w-full items-center justify-center rounded-full border border-border bg-background text-2xs text-faint-foreground">
    {data.event === 'start' ? t('boundaryStart') : t('boundaryComplete')}
    <Handle type="target" position={Position.Left} isConnectable={false} className="opacity-0" />
    <Handle type="source" position={Position.Right} isConnectable={false} className="opacity-0" />
  </div>
}

export function PhaseNodeView({ data, selected }: NodeProps<PhaseNode>) {
  const t = useMessages(workflowsMessages)
  const endpoint = data.endpoint
  return (
    <div data-phase-node data-foreign={data.foreign || undefined}
      className={cn('box-border h-full w-full overflow-hidden rounded-xl border bg-card px-3 py-2.5',
        data.foreign ? 'cursor-pointer border-dashed border-muted-foreground/60' : 'border-accent-line/30',
        selected && 'ring-2 ring-accent-line', data.broken && 'border-destructive')}>
      <span dir="auto" className="font-mono text-2xs text-accent-line">
        {endpoint ? `${taskLabel(endpoint.task)} · P${endpoint.phase_number}` : t('phaseMissing')}
      </span>
      <p dir="auto" className="mt-1 truncate text-sm font-semibold" title={endpoint?.title}>
        {endpoint?.title ?? t('phaseUnavailableDependency')}
      </p>
      <p dir="auto" className="mt-1 line-clamp-2 text-xs text-muted-foreground">
        {(data.unavailable ? t('phaseUnavailable') : data.broken) ?? data.phase?.goal ?? `${endpoint?.plan_title} · v${endpoint?.version}`}
      </p>
      {data.phase && <p dir="auto" className="mt-1 truncate text-2xs text-faint-foreground">
        {t('phaseAcceptance', { items: data.phase.acceptance.join(', ') || '—' })}
      </p>}
      <Handle type="target" position={Position.Left} isConnectable={false} className="opacity-0" />
      <Handle type="source" position={Position.Right} isConnectable={false} className="opacity-0" />
    </div>
  )
}
