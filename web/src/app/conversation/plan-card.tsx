import { SkeletonContent } from '@/components/ui/skeleton'

import { Link } from '@tanstack/react-router'
import { ExternalLink, Layers } from 'lucide-react'
import type { ReactNode } from 'react'
import type { Plan, PlanTask } from '@/api/workflows'
import type { ThreadEntry } from '@/api/threads'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { conversationMessages } from './conversation-messages'
import { PlanDecision } from './plan-decision'
import { planRefs } from './plan-refs'
import { PlanGraph } from '@/app/workflows'
import { usePlan } from '@/app/workflows'
import { ApprovedBy } from '@/app/design'

export function PlanCard({
  entry,
  projectId,
  decides,
  onPointAt,
}: {
  entry: ThreadEntry
  projectId: string
  /** A draft is approved or sent back here. */
  decides: boolean
  onPointAt: (plan: Plan, task: PlanTask) => void
}) {
  const { workflowId, taskId } = planRefs(entry)
  // A card without its version cannot draw one; it still says what it was.
  if (workflowId === null) {
    return (
      <p dir="auto" className="text-xs text-faint-foreground">
        {entry.body}
      </p>
    )
  }
  return (
    <LiveCard
      workflowId={workflowId}
      taskId={taskId}
      body={entry.body}
      projectId={projectId}
      decidesIn={decides ? entry.thread_id : null}
      onPointAt={onPointAt}
    />
  )
}

function LiveCard({
  workflowId,
  taskId,
  body,
  projectId,
  decidesIn,
  onPointAt,
}: {
  workflowId: string
  taskId: string | null
  body: string
  projectId: string
  /** The conversation the card's decision belongs to; none on a card that only shows the plan. */
  decidesIn: string | null
  onPointAt: (plan: Plan, task: PlanTask) => void
}) {
  const t = useMessages(conversationMessages)
  // Pinned to its version: it follows that version's edits, never the next one.
  const plan = usePlan(workflowId)
  const p = plan.data
  const shownTask = p?.tasks.find((t) => t.id === taskId)?.number

  return (
    <section
      data-plan-card={workflowId}
      aria-label={body}
      className="overflow-hidden surface-panel rounded-2xl"
    >
      {p === undefined ? (
        <div className="space-y-2 px-4 py-3">
          <p dir="auto" className="text-xs text-muted-foreground">
            {body}
          </p>
          {plan.isError ? (
            <ErrorLine error={plan.error} />
          ) : (
            <SkeletonContent label={t('readingPlan')} />
          )}
        </div>
      ) : (
        <>
          <PlanHeading plan={p} projectId={projectId} />
          <PlanGraph
            plan={p}
            compact
            focusTask={shownTask}
            onSelectTask={(task) => onPointAt(p, task)}
          />
          {decidesIn !== null && p.state === 'Draft' && p.plan_state === 'Active' &&
            <PlanDecision plan={p} threadId={decidesIn} />}
        </>
      )}
    </section>
  )
}

/** "Plan v2 · revision 7", the plan's title, and **Open plan**: the head of
 * a card and of the side panel. `children` go at its end. */
export function PlanHeading({
  plan,
  projectId,
  children,
}: {
  plan: Plan
  projectId: string
  children?: ReactNode
}) {
  const t = useMessages(conversationMessages)
  return (
    <header className="flex items-center justify-between gap-3 border-b border-accent-line/15 bg-accent/10 px-4 py-2.5">
      <div className="flex min-w-0 items-center gap-2.5">
        <div className="flex size-7 shrink-0 items-center justify-center rounded-lg border border-accent-line/30 bg-accent/15">
          <Layers aria-hidden className="size-3.5 text-accent-line" />
        </div>
        <div className="min-w-0">
          <h2 dir="auto" className="truncate text-sm font-semibold text-card-foreground">
            {plan.title}
          </h2>
          <p dir="auto" className="text-xs text-faint-foreground">
            {t('planVersion', { version: plan.version, revision: plan.revision })}
            {plan.state === 'Frozen' && ` · ${t('approved')}`}
          </p>
          {plan.state === 'Frozen' && <p className="text-xs text-faint-foreground">
            <ApprovedBy by={plan.approved_by} projectId={projectId} /></p>}
        </div>
      </div>
      <div className="flex shrink-0 items-center gap-1">
        <Link
          to="/projects/$projectId/workflows/$workflowId"
          params={{ projectId, workflowId: plan.id }}
          className="flex items-center gap-1.5 rounded-lg border border-accent-line/25 bg-accent/10 px-2.5 py-1 text-xs font-medium text-accent-foreground transition-colors hover:bg-accent/25 hover:text-foreground"
        >
          <ExternalLink aria-hidden className="size-3" />
          <span dir="auto">{t('openPlan')}</span>
        </Link>
        {children}
      </div>
    </header>
  )
}
