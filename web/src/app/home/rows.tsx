// One job: a waiting item and an executor run, each as a row that opens where it is dealt with.
import { tr } from '@/i18n'
import { taskLabel } from '@/api/task-label'
import { plainModel } from '@/api/model-groups'
import { cn } from 'cn'
import { Link } from '@tanstack/react-router'
import { ChevronRight, CircleAlert, CircleCheck, CircleStop, Flag, GitMerge, Gavel, Layers, LoaderCircle, MessageCircleQuestion, Network, Target, Workflow } from 'lucide-react'
import type { WaitingItem, WaitingWork } from '@/api/design'
import type { AttemptState } from '@/api/runs'
import { waitingLabel } from '@/app/design/waiting-item'
import { ago } from '@/app/ago'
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
    case 'exception': return tr('home.asksToUse', { path: item.path, to_layer: item.to_layer })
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
          <span dir="auto" className="block truncate text-lead text-sm font-medium">{text !== '' ? text : waitingLabel(item)}</span>
          <span className="block truncate text-xs text-muted-foreground">
            {text !== '' && waitingLabel(item)}{named && <>{text !== '' && ' · '}<bdi>{project.name}</bdi></>}{(text !== '' || named) && ' · '}{ago(item.created_at)}
          </span>
        </span>
        <span className="shrink-0 text-xs font-medium text-accent-line max-sm:hidden">{tr('home.review')}</span>
        <ChevronRight aria-hidden className="size-4 shrink-0 text-faint-foreground" />
      </Link>
    </li>
  )
}

const WORK = {
  question: { Icon: MessageCircleQuestion, act: tr('home.answer') },
  structure: { Icon: Layers, act: tr('home.review') },
  plan: { Icon: Workflow, act: tr('home.approve') },
  merge: { Icon: GitMerge, act: tr('home.merge') },
  task: { Icon: CircleStop, act: tr('home.open') },
} as const

function workSaid(item: WaitingWork): { title: string; about: string } {
  switch (item.kind) {
    case 'question': return { title: item.title, about: tr('home.thePlannerAsksYouAndGoesOn') }
    case 'structure': return { title: item.title, about: tr('home.aStructureIsProposedItsCardIn') }
    case 'plan': return { title: item.title, about: tr('home.versionOfThePlanIsReadyFor', { version: item.version }) }
    case 'merge': return { title: item.title, about: item.note ?? tr('home.everyTaskIsDoneOnReadIt', { branch: item.branch, base: item.base }) }
    case 'task': return { title: `${taskLabel(item.task)} · ${item.title}`, about: tr('home.itStartsAgainWhenYouSaySo', { STATES: STATES[item.state].label }) }
  }
}

/** Work that goes on only once the person acts: opens the page to act on. */
export function WorkRow({ of: { project, item }, named }: { of: InProject<WaitingWork>; named?: boolean }) {
  const { Icon, act } = WORK[item.kind]
  const { title, about } = workSaid(item)
  const inside = <>
    <Icon aria-hidden className="size-4 shrink-0 text-warning" />
    <span className="min-w-0 flex-1">
      <span dir="auto" className="block truncate text-lead text-sm font-medium">{title}</span>
      <span className="block truncate text-xs text-muted-foreground">{about}{named && <> · <bdi>{project.name}</bdi></>}</span>
    </span>
    <span className="shrink-0 text-xs font-medium text-accent-line max-sm:hidden">{act}</span>
    <ChevronRight aria-hidden className="size-4 shrink-0 text-faint-foreground" />
  </>
  return (
    <li>
      {item.kind === 'task'
        ? <Link to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task" className={rowClass}
          params={{ projectId: project.id, workflowId: item.workflow_id, version: String(item.version), task: String(item.task) }}>{inside}</Link>
        : item.kind === 'structure' || item.kind === 'question'
        ? <Link to="/projects/$projectId/threads/$threadId" className={rowClass}
          params={{ projectId: project.id, threadId: item.thread_id }}>{inside}</Link>
        : <Link to="/projects/$projectId/workflows/$workflowId" className={rowClass}
          params={{ projectId: project.id, workflowId: item.workflow_id }}>{inside}</Link>}
    </li>
  )
}

const STATES: Record<AttemptState, { label: string; Icon: typeof CircleCheck; className: string }> = {
  running: { label: tr('home.running'), Icon: LoaderCircle, className: 'text-accent-line motion-safe:animate-spin' },
  committed: { label: tr('home.committed'), Icon: CircleCheck, className: 'text-success' },
  stopped: { label: tr('home.stopped'), Icon: CircleStop, className: 'text-muted-foreground' },
  interrupted: { label: tr('home.interrupted'), Icon: CircleStop, className: 'text-warning' },
  failed: { label: tr('home.failed'), Icon: CircleAlert, className: 'text-destructive-foreground' },
}

export function ExecutionRow({ of: { project, item }, named }: { of: InProject<ProjectExecution>; named?: boolean }) {
  const { label, Icon, className } = STATES[item.state]
  return (
    <li>
      <Link to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task" className={rowClass}
        params={{ projectId: project.id, workflowId: item.workflow_id, version: String(item.version), task: String(item.task) }}>
        <Icon aria-hidden className={cn('size-4 shrink-0', className)} />
        <span className="min-w-0 flex-1">
          <span dir="auto" className="block truncate text-lead text-sm font-medium">{taskLabel(item.task)} · {item.task_title ?? tr('home.task')}</span>
          <span className="block truncate text-xs text-muted-foreground">
            {named && <><bdi>{project.name}</bdi> · </>}<bdi>{item.plan_title ?? tr('home.plan')}</bdi> · {plainModel(item.model)}
          </span>
        </span>
        <span className="shrink-0 text-xs text-muted-foreground">{label} · {ago(item.ended_at ?? item.started_at)}</span>
      </Link>
    </li>
  )
}
