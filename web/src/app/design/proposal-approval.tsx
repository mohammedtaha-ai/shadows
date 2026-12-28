import { tr } from '@/i18n'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'
import { ApprovedBy } from './approved-by'
import type { ProposalApprovalState } from './use-proposal-approval'

export function ProposalApproval({ approval, buttonLabel, textClass }: {
  approval: ProposalApprovalState
  buttonLabel: string
  textClass: string
}) {
  return <>
    <p role="status" className={textClass}>{approval.status}</p>
    {approval.approved && <p className={textClass}>
      <ApprovedBy by={approval.approvedBy} projectId={approval.projectId}
        connectionId={approval.connectionId} /></p>}
    {(approval.canApprove || approval.canDecline) && <div className="flex gap-2">
      {approval.canApprove && <Button size="sm" onClick={approval.submit}
        disabled={approval.isPending}>{buttonLabel}</Button>}
      {approval.canDecline && <Button size="sm" variant="outline" onClick={approval.submitDecline}
        disabled={approval.isPending}>{tr('design.decline')}</Button>}
    </div>}
    {approval.queryError !== null && <ErrorLine error={approval.queryError} />}
    {approval.approvalError !== null && <ErrorLine error={approval.approvalError} />}
  </>
}
