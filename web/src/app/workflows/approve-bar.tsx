import type { Plan } from '@/api/workflows'
import { useMessages } from '@/i18n'
import { workflowsMessages } from './messages'
import { ApprovalNeeds, ApproveButton } from './plan-approval'
import { usePlanApproval } from './use-plan-approval'

/** The approval of a Draft across the top of its page. */
export function ApproveBar({ plan }: { plan: Plan }) {
  const t = useMessages(workflowsMessages)
  const approval = usePlanApproval(plan)
  return (
    <section
      aria-label={t('approvalLabel')}
      className="flex items-start justify-between gap-4 border-b border-border px-6 py-3"
    >
      <ApprovalNeeds approval={approval} />
      <ApproveButton approval={approval} className="shrink-0" />
    </section>
  )
}
