// One job: whether the project has a first map to add to.
import { useQuery } from '@tanstack/react-query'
import { mapProposalsQuery, stageQuery } from '@/api/design'

/** Whether a first map was accepted, so a person may add parts of their own. */
export function useMapApproved(projectId: string): boolean {
  const stage = useQuery(stageQuery(projectId))
  const proposals = useQuery(mapProposalsQuery(projectId))
  return (stage.data?.map_revision ?? 0) > 0 || (proposals.data?.some(p => p.action === 'first' && p.status === 'Approved') ?? false)
}
