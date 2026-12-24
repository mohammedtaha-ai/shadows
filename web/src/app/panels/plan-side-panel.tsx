import { SkeletonContent } from '@/components/ui/skeleton'
// One job: one plan version in the side panel, as a graph.

import { ArrowLeft } from 'lucide-react'
import type { Viewport } from '@xyflow/react'
import type { Plan, PlanTask } from '@/api/workflows'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { conversationMessages } from '../conversation/conversation-messages'
import { PlanGraph } from '@/app/workflows'
import { usePlan } from '@/app/workflows'
import { PlanHeading } from '@/app/conversation/plan-card'

/** The version shown beside the conversation and its optional focused task. */
export interface SideShown {
  readonly workflowId: string
  readonly taskNumber: number | null
}

export function PlanSidePanel({
  shown,
  projectId,
  onClose,
  onPointAt,
  initialViewport,
  onViewportChange,
}: {
  shown: SideShown
  projectId: string
  onClose: () => void
  onPointAt: (plan: Plan, task: PlanTask) => void
  initialViewport?: Viewport
  onViewportChange?: (viewport: Viewport) => void
}) {
  const t = useMessages(conversationMessages)
  const plan = usePlan(shown.workflowId)
  const p = plan.data
  const close = (
    <button
      type="button"
      onClick={onClose}
      aria-label={t('backToPlans')}
      className="rounded-lg border border-accent-line/20 bg-accent/10 p-1 text-muted-foreground transition-colors hover:bg-accent/25 hover:text-foreground"
    >
      <ArrowLeft className="size-3.5 rtl:rotate-180" aria-hidden />
    </button>
  )

  return (
    <aside
      aria-label={t('planBeside')}
      className="flex min-h-0 min-w-0 flex-1 flex-col"
    >
      {p === undefined ? (
        <div className="flex items-start justify-between gap-2 px-4 py-3">
          {plan.isError ? (
            <ErrorLine error={plan.error} />
          ) : (
            <SkeletonContent label={t('readingPlan')} layout="detail" />
          )}
          {close}
        </div>
      ) : (
        <>
          <PlanHeading plan={p} projectId={projectId}>
            {close}
          </PlanHeading>
          <div className="min-h-0 flex-1">
            <PlanGraph
              plan={p}
              focusTask={shown.taskNumber ?? undefined}
              onSelectTask={(task) => onPointAt(p, task)}
              initialViewport={initialViewport}
              onViewportChange={onViewportChange}
            />
          </div>
        </>
      )}
    </aside>
  )
}
