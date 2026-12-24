// One job: a waiting item and an executor run, each as a row that opens where it is dealt with.
import { taskLabel } from '@/api/task-label'
import { cn } from 'cn'
import { Link } from '@tanstack/react-router'
import { ChevronRight, CircleAlert, CircleCheck, CircleStop, Flag, Gavel, LoaderCircle, Network, Target } from 'lucide-react'
import type { WaitingItem } from '@/api/design'
import type { AttemptState } from '@/api/runs'
import { waitingLabel } from '@/app/design/waiting-item'
import { useAgo } from './ago'
import type { InProject } from './feed'
import type { ProjectExecution } from '@/api/runs'
import { rowClass } from './section'
import { useMessages } from '@/i18n'
import { homeMessages } from '../home-messages'
import { designMessages } from '../design-messages'

const KIND_ICONS = { vision: Target, decision: Gavel, map: Network, roadmap: Flag } as const

function said(item: WaitingItem): string {
  switch (item.kind) {
    case 'decision': return item.title
    case 'vision': return item.text ?? item.old_text ?? ''
    case 'roadmap': return item.outcomes.map(outcome => outcome.content.title).join(' · ')
    case 'map': return ''
  }
}

/** `named` adds the project, where rows of several stand together. */
export function WaitingRow({ of: { project, item }, named }: { of: InProject<WaitingItem>; named?: boolean }) {
  const t = useMessages(homeMessages)
  const say = useMessages(designMessages)
  const ago = useAgo()
  const Icon = KIND_ICONS[item.kind]
  const text = said(item)
  return (
    <li>
      <Link to="/projects/$projectId/waiting" params={{ projectId: project.id }} className={rowClass}>
        <Icon aria-hidden className="size-4 shrink-0 text-warning" />
        <span className="min-w-0 flex-1">
          <span dir="auto" className="block truncate text-start text-sm font-medium">{text !== '' ? text : waitingLabel(item, say)}</span>
          <span className="block truncate text-xs text-muted-foreground">
            {text !== '' && waitingLabel(item, say)}{named && <>{text !== '' && ' · '}<bdi>{project.name}</bdi></>} · <bdi>{ago(item.created_at)}</bdi>
          </span>
        </span>
        <span className="shrink-0 text-xs font-medium text-accent-line max-sm:hidden">{t('review')}</span>
        <ChevronRight aria-hidden className="size-4 shrink-0 text-faint-foreground rtl:-scale-x-100" />
      </Link>
    </li>
  )
}

const STATES: Record<AttemptState, { label: AttemptState; Icon: typeof CircleCheck; className: string }> = {
  running: { label: 'running', Icon: LoaderCircle, className: 'text-accent-line motion-safe:animate-spin' },
  committed: { label: 'committed', Icon: CircleCheck, className: 'text-success' },
  stopped: { label: 'stopped', Icon: CircleStop, className: 'text-muted-foreground' },
  interrupted: { label: 'interrupted', Icon: CircleStop, className: 'text-warning' },
  failed: { label: 'failed', Icon: CircleAlert, className: 'text-destructive-foreground' },
}

export function ExecutionRow({ of: { project, item }, named }: { of: InProject<ProjectExecution>; named?: boolean }) {
  const t = useMessages(homeMessages)
  const ago = useAgo()
  const { label, Icon, className } = STATES[item.state]
  return (
    <li>
      <Link to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task" className={rowClass}
        params={{ projectId: project.id, workflowId: item.workflow_id, version: String(item.version), task: String(item.task) }}>
        <Icon aria-hidden className={cn('size-4 shrink-0', className)} />
        <span className="min-w-0 flex-1">
          <span dir="auto" className="block truncate text-start text-sm font-medium">{taskLabel(item.task)} · {item.task_title ?? t('task')}</span>
          <span className="block truncate text-xs text-muted-foreground">
            {named && <><bdi>{project.name}</bdi> · </>}<bdi>{item.plan_title ?? t('plan')}</bdi> · {item.model}
          </span>
        </span>
        <span className="shrink-0 text-xs text-muted-foreground">{t(label)} · {ago(item.ended_at ?? item.started_at)}</span>
      </Link>
    </li>
  )
}
