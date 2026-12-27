// One job: the branches of the project's plans, on top of the panel's Changes section.
import { tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import type { PlanBranch } from '@/api/branches'
import { planQuery } from '@/api/workflows'
import { ErrorLine } from '../error-line'
import { BranchView } from './branch-view'

export function PanelBranches({ projectId, plans, error, retry }: { projectId: string; plans: PlanBranch[]; error: Error | null; retry: () => void }) {
  return <>
    {error !== null && <div className="p-3"><ErrorLine error={error} onRetry={retry} /></div>}
    {plans.map(plan => <div key={plan.plan_id} className="space-y-3 border-b border-border/70 p-3">
      <PlanName projectId={projectId} workflowId={plan.workflow_id} />
      {[plan.branch, ...plan.task_branches].filter(branch => branch.state !== 'none' && branch.state !== 'planned')
        .map(branch => <BranchView key={branch.task ?? 0} workflowId={plan.workflow_id} branch={branch} settings={plan.project} />)}
    </div>)}
  </>
}

function PlanName({ projectId, workflowId }: { projectId: string; workflowId: string }) {
  const plan = useQuery(planQuery(workflowId)).data
  return (
    <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId }}
      className="block truncate rounded text-[13px] font-semibold underline-offset-4 outline-none hover:underline focus-visible:ring-3 focus-visible:ring-ring/50">
      <bdi>{plan?.title ?? tr('branches.plan')}</bdi>
    </Link>
  )
}
