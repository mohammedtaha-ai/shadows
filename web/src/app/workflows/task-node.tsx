// Each node fills the fixed box `layout.ts` sized for it; the rows here have
// the fixed heights that sizing assumed. Every text element carries
// `dir="auto"`, so an Arabic title, goal or path reads right to left inside
// its row.

import { taskLabel } from '@/api/task-label'
import { cn } from 'cn'
import { Handle, type NodeProps, Position } from '@xyflow/react'
import type { StartNode, TaskNode as TaskNodeType } from './layout'
import { TaskStateMark } from '../task-state-mark'
import { useMessages } from '@/i18n'
import { workflowsMessages } from './messages'

/** Edges attach here; nobody drags a new link out of a plan. */
function Handles() {
  return (
    <>
      <Handle type="target" position={Position.Left} isConnectable={false} className="opacity-0" />
      <Handle type="source" position={Position.Right} isConnectable={false} className="opacity-0" />
    </>
  )
}

export function StartNodeView({ data }: NodeProps<StartNode>) {
  const t = useMessages(workflowsMessages)
  return (
    <div className="box-border flex h-full w-full flex-col overflow-hidden rounded-xl surface-glow px-3 py-2.5">
      <span
        dir="auto"
        className="h-4 text-2xs leading-4 font-semibold tracking-wider text-accent-line uppercase"
      >
        {t('nodePlan')}
      </span>
      <p dir="auto" className="mt-1 h-5 truncate text-sm leading-5 font-semibold text-foreground">
        {data.title}
      </p>
      <p dir="auto" className="mt-1 line-clamp-3 h-12 text-xs leading-4 text-muted-foreground">
        {data.goal}
      </p>
      <Handles />
    </div>
  )
}

export function TaskNodeView({ data, selected }: NodeProps<TaskNodeType>) {
  const t = useMessages(workflowsMessages)
  const { task, changed, focused, state } = data
  const outline = focused
    ? 'border-accent-line ring-2 ring-accent-line/60 shadow-lg'
    : changed
      ? 'border-accent-line/80'
      : selected
        ? 'border-accent-line/70'
        : 'border-accent-line/25 hover:border-accent-line/55'
  return (
    <div
      data-changed={changed || undefined}
      className={cn(
        'box-border flex h-full w-full cursor-pointer flex-col overflow-hidden rounded-xl border px-3 py-2.5 transition-colors',
        changed ? 'bg-secondary' : 'bg-card',
        task.part_of != null && 'border-dashed',
        outline,
      )}
    >
      {/* When the row is short, what the task is part of gives way first; how it stands never does. */}
      <div className="flex h-4 items-center gap-2 text-2xs leading-4">
        <span
          dir="auto"
          className="shrink-0 rounded bg-accent-line/15 px-1.5 font-mono font-semibold text-accent-line"
        >
          {taskLabel(task.number)}
        </span>
        {task.part_of != null && (
          <span dir="auto" className="min-w-0 truncate text-faint-foreground">{t('partOf', { task: taskLabel(task.part_of) })}</span>
        )}
        {/* The margin follows the row's direction, not that of the words in it. */}
        <span className="ms-auto flex shrink-0 items-center gap-2 empty:hidden">
          {changed && (
            <span dir="auto" className="rounded bg-accent-line/20 px-1.5 text-secondary-foreground">
              {t('nodeChanged')}
            </span>
          )}
          {state !== undefined && (
            <span dir="auto" className="flex">
              <TaskStateMark state={state} className="leading-4 font-medium" />
            </span>
          )}
        </span>
      </div>
      <p
        dir="auto"
        title={task.title}
        className="mt-1 h-5 truncate text-sm leading-5 font-semibold text-foreground"
      >
        {task.title}
      </p>
      <p dir="auto" className="mt-1 line-clamp-2 h-8 text-xs leading-4 text-muted-foreground">
        {task.part_of == null ? task.goal : task.acceptance.map(item => item.text).join(' · ')}
      </p>
      {(data.writes.length > 0 || data.needs !== null || data.waits.length > 0) && (
        <div className="mt-1.5 text-2xs leading-4">
          {data.writes.map((path) => (
            <p
              key={path}
              dir="ltr"
              title={path}
              className="h-4 truncate font-mono text-faint-foreground"
            >
              {path}
            </p>
          ))}
          {data.moreWrites > 0 && (
            <p dir="auto" className="h-4 text-faint-foreground">
              {t('nodeMoreWrites', { n: data.moreWrites })}
            </p>
          )}
          {data.needs !== null && (
            <p dir="auto" className="h-4 truncate text-success">
              {t('nodeNeeds', { names: data.needNames.join(', ') })}
            </p>
          )}
          {data.waitList.map((wait) => (
            <p key={`${wait.count}:${wait.name}`} dir="auto" className="h-4 truncate text-warning italic">
              {t(wait.count === 1 ? 'nodeWaitsOne' : 'nodeWaitsMany', { count: wait.count, name: wait.name })}
            </p>
          ))}
        </div>
      )}
      <Handles />
    </div>
  )
}
