// One job: which plans' branches the Activity panel shows.
import { useQueries, useQuery } from '@tanstack/react-query'
import { planBranchQuery, projectBranchesQuery, type PlanBranch } from '@/api/branches'
import { projectExecutionsQuery } from '@/api/runs'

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
