// One job: the branches of the project's plans, on top of the panel's Changes section.
import { useQueries, useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { planBranchQuery, projectBranchesQuery, type PlanBranch } from '@/api/branches'
import { planQuery } from '@/api/workflows'
import { projectExecutionsQuery } from '@/api/runs'
import { ErrorLine } from '../error-line'
import { BranchView } from './branch-view'

const SHOWN = 4

/** The open branches, then the plans that ran lately, so a merge does not make its branch vanish. */
export function usePanelBranches(projectId: string): { plans: PlanBranch[]; error: Error | null; retry: () => void } {
  const project = useQuery(projectBranchesQuery(projectId))
  const executions = useQuery(projectExecutionsQuery(projectId))
  const ids = [...new Set([...(project.data?.open.map(open => open.workflow_id) ?? []), ...(executions.data?.map(row => row.workflow_id) ?? [])])]
  const reads = useQueries({ queries: ids.slice(0, SHOWN * 2).map(id => planBranchQuery(id)) })
  const seen = new Set<string>()
  const plans = reads.flatMap(read => {
    const data = read.data
    if (data === undefined || data.branch.state === 'none' || data.branch.state === 'planned' || seen.has(data.plan_id)) return []
    seen.add(data.plan_id)
    return [data]
  })
  return { plans: plans.slice(0, SHOWN), error: project.error, retry: () => { void project.refetch() } }
}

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
      <bdi>{plan?.title ?? 'Plan'}</bdi>
    </Link>
  )
}
