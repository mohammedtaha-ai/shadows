import { Button } from '@/components/ui/button'
import { Decline } from '../decline'
import { ErrorLine } from '../error-line'
import { useFocusReturn } from '../focus-return'
import { ApprovedBy } from './approved-by'
import type { ProposalApprovalState } from './use-proposal-approval'

export function ProposalApproval({ approval, threadId, name, buttonLabel, textClass }: {
  approval: ProposalApprovalState
  /** The conversation that hears why it is declined; none for an agent from outside. */
  threadId: string | null
  /** The proposal as a message to its agent names it. */
  name: string
  buttonLabel: string
  textClass: string
}) {
  const pressed = useFocusReturn(approval.approving)
  return <>
    <p role="status" className={textClass}>{approval.status}</p>
    {approval.approved && <p className={textClass}>
      <ApprovedBy by={approval.approvedBy} projectId={approval.projectId}
        connectionId={approval.connectionId} /></p>}
    <div className="flex flex-wrap gap-2 empty:hidden">
      {approval.canApprove && <Button size="sm" onClick={e => { pressed(e.currentTarget); approval.submit() }}
        disabled={approval.isPending}>{buttonLabel}</Button>}
      <Decline threadId={threadId} about={`proposal:${approval.proposalId}`} name={name} canDecline={approval.canDecline}
        busy={approval.isPending} onDecline={approval.submitDecline} />
    </div>
    {approval.queryError !== null && <ErrorLine error={approval.queryError} />}
    {approval.approvalError !== null && <ErrorLine error={approval.approvalError} />}
  </>
}
