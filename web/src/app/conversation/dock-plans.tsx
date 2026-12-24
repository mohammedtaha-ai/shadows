import { useQuery } from '@tanstack/react-query'
import { ChevronRight, Layers } from 'lucide-react'
import { plansQuery } from '@/api/workflows'
import { stateLabel } from '@/app/workflows/plan-state'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { conversationMessages } from './conversation-messages'
import type { SideShown } from './plan-side-panel'

export function DockPlans({ projectId, onOpenPlan }: {
  projectId: string
  onOpenPlan: (shown: SideShown) => void
}) {
  const t = useMessages(conversationMessages)
  const plans = useQuery(plansQuery(projectId))
  return (
    <section className="min-h-0 flex-1 overflow-y-auto p-3" aria-label={t('projectPlans')}>
      <h2 className="mb-2 px-2 text-sm font-medium">{t('projectPlans')}</h2>
      {plans.isError && <ErrorLine error={plans.error} />}
      {plans.data === undefined && plans.isPending && <SkeletonContent label={t('readingPlans')} layout="detail" />}
      {plans.data?.length === 0 && <p className="px-2 text-sm text-muted-foreground">{t('noPlans')}</p>}
      {plans.data?.map(plan => (
        <button key={plan.id} type="button" aria-label={plan.title}
          onClick={() => onOpenPlan({ workflowId: plan.id, taskNumber: null })}
          className="flex w-full items-center gap-3 rounded-lg px-2 py-2.5 text-start hover:bg-accent/20"
        >
          <span className="grid size-8 shrink-0 place-items-center rounded-lg border border-accent-line/25 bg-accent/10">
            <Layers className="size-4 text-accent-line" aria-hidden />
          </span>
          <span className="min-w-0 flex-1">
            <bdi className="block truncate text-sm font-medium">{plan.title}</bdi>
            <span className="text-xs text-muted-foreground">{stateLabel(plan)}</span>
          </span>
          <ChevronRight className="rtl:-scale-x-100 size-4 text-faint-foreground" aria-hidden />
        </button>
      ))}
    </section>
  )
}
