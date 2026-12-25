// One job: a waiting item and an executor run, each as a row that opens where it is dealt with.
import { plainModel } from '@/api/model-groups'
import { cn } from 'cn'
import { Link } from '@tanstack/react-router'
import { ChevronRight, CircleAlert, CircleCheck, CircleStop, Flag, Gavel, Layers, LoaderCircle, Network, Target } from 'lucide-react'
import type { WaitingItem } from '@/api/design'
import type { AttemptState } from '@/api/runs'
import { waitingLabel } from '@/app/design/waiting-item'
import { ago } from './ago'
import type { InProject } from './feed'
import type { ProjectExecution } from '@/api/runs'
import { rowClass } from './section'

const KIND_ICONS = { vision: Target, decision: Gavel, map: Network, roadmap: Flag, exception: Layers } as const

function said(item: WaitingItem): string {
  switch (item.kind) {
    case 'decision': return item.title
    case 'vision': return item.text ?? item.old_text ?? ''
    case 'roadmap': return item.outcomes.map(outcome => outcome.content.title).join(' · ')
    case 'map': return ''
    case 'exception': return `${item.path} asks to use ${item.to_layer}`
  }
}

/** `named` adds the project, where rows of several stand together. */
export function WaitingRow({ of: { project, item }, named }: { of: InProject<WaitingItem>; named?: boolean }) {
  const Icon = KIND_ICONS[item.kind]
  const text = said(item)
  return (
    <li>
      <Link to="/projects/$projectId/waiting" params={{ projectId: project.id }} className={rowClass}>
        <Icon aria-hidden className="size-4 shrink-0 text-warning" />
        <span className="min-w-0 flex-1">
          <span dir="auto" className="block truncate text-left text-sm font-medium">{text !== '' ? text : waitingLabel(item)}</span>
          <span className="block truncate text-xs text-muted-foreground">
            {text !== '' && waitingLabel(item)}{named && <>{text !== '' && ' · '}<bdi>{project.name}</bdi></>}{(text !== '' || named) && ' · '}{ago(item.created_at)}
          </span>
        </span>
        <span className="shrink-0 text-xs font-medium text-accent-line max-sm:hidden">Review</span>
        <ChevronRight aria-hidden className="size-4 shrink-0 text-faint-foreground" />
      </Link>
    </li>
  )
}

const STATES: Record<AttemptState, { label: string; Icon: typeof CircleCheck; className: string }> = {
  running: { label: 'Running', Icon: LoaderCircle, className: 'text-accent-line motion-safe:animate-spin' },
  committed: { label: 'Committed', Icon: CircleCheck, className: 'text-success' },
  stopped: { label: 'Stopped', Icon: CircleStop, className: 'text-muted-foreground' },
  interrupted: { label: 'Interrupted', Icon: CircleStop, className: 'text-warning' },
  failed: { label: 'Failed', Icon: CircleAlert, className: 'text-destructive-foreground' },
}

export function ExecutionRow({ of: { project, item }, named }: { of: InProject<ProjectExecution>; named?: boolean }) {
  const { label, Icon, className } = STATES[item.state]
  return (
    <li>
      <Link to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task" className={rowClass}
        params={{ projectId: project.id, workflowId: item.workflow_id, version: String(item.version), task: String(item.task) }}>
        <Icon aria-hidden className={cn('size-4 shrink-0', className)} />
        <span className="min-w-0 flex-1">
          <span dir="auto" className="block truncate text-left text-sm font-medium">T{item.task} · {item.task_title ?? 'Task'}</span>
          <span className="block truncate text-xs text-muted-foreground">
            {named && <><bdi>{project.name}</bdi> · </>}<bdi>{item.plan_title ?? 'Plan'}</bdi> · {plainModel(item.model)}
          </span>
        </span>
        <span className="shrink-0 text-xs text-muted-foreground">{label} · {ago(item.ended_at ?? item.started_at)}</span>
      </Link>
    </li>
  )
}
