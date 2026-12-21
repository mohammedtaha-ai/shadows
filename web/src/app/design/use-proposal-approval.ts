import { useMutation, useQuery, useQueryClient, type UseQueryOptions } from '@tanstack/react-query'
import { useRef } from 'react'
import { type Attempt, attemptFor } from '@/api/command-id'
import { designKeys, type MapProposal, type RoadmapProposal, type VisionProposal } from '@/api/design'

type Proposal = VisionProposal | MapProposal | RoadmapProposal

export function useProposalApproval<T extends Proposal>({
  projectId, proposalId, proposalsQuery, approveProposal, declineProposal, approvedSuffix, external = false,
}: {
  projectId: string
  proposalId: string | null
  proposalsQuery: UseQueryOptions<T[], Error, T[], string[]>
  approveProposal: (projectId: string, proposalId: string, commandId: string) => Promise<unknown>
  // The person says no to a pending proposal; absent, the card offers approval only.
  declineProposal?: (projectId: string, proposalId: string, commandId: string) => Promise<unknown>
  approvedSuffix?: (live: T) => string
  // An external proposal has no conversation, so its outdated line names its agent, not the Planner.
  external?: boolean
}) {
  const client = useQueryClient()
  const query = useQuery({ ...proposalsQuery, enabled: proposalId !== null })
  const attempt = useRef<Attempt | null>(null)
  const approve = useMutation({
    mutationFn: (sent: { proposalId: string; commandId: string }) =>
      approveProposal(projectId, sent.proposalId, sent.commandId),
    onSuccess: () => {
      attempt.current = null
      void client.invalidateQueries({ queryKey: designKeys.all(projectId) })
    },
    onError: () => {
      void client.invalidateQueries({ queryKey: designKeys.all(projectId) })
    },
  })
  const declineAttempt = useRef<Attempt | null>(null)
  const decline = useMutation({
    mutationFn: (sent: { proposalId: string; commandId: string }) =>
      declineProposal!(projectId, sent.proposalId, sent.commandId),
    onSuccess: () => {
      declineAttempt.current = null
      void client.invalidateQueries({ queryKey: designKeys.all(projectId) })
    },
    onError: () => {
      void client.invalidateQueries({ queryKey: designKeys.all(projectId) })
    },
  })
  const live = query.data?.find(p => p.id === proposalId)
  const status = live?.status === 'Approved' ? `Approved${approvedSuffix?.(live) ?? ''}`
    : live?.status === 'Declined' ? 'Declined'
    : live?.withdrawn_at != null ? 'Withdrawn'
    : live?.status === 'Superseded' ? 'Superseded'
    : live?.outdated ? (external ? 'Outdated — ask its agent to propose again' : 'Outdated — ask the Planner to propose again')
    : live?.status === 'Pending' ? 'Pending'
    : query.isPending ? 'Loading status…' : 'Status unavailable'
  const submit = () => {
    if (proposalId === null) return
    attempt.current = attemptFor(attempt.current, { projectId, proposalId })
    approve.mutate({ proposalId, commandId: attempt.current.commandId })
  }
  const submitDecline = () => {
    if (proposalId === null || declineProposal === undefined) return
    declineAttempt.current = attemptFor(declineAttempt.current, { projectId, proposalId, decline: true })
    decline.mutate({ proposalId, commandId: declineAttempt.current.commandId })
  }
  return {
    projectId, status, approved: live?.status === 'Approved', approvedBy: live?.approved_by,
    connectionId: live?.connection_id,
    canApprove: live?.status === 'Pending' && !live.outdated && query.error === null,
    canDecline: declineProposal !== undefined && live?.status === 'Pending' && query.error === null,
    isPending: approve.isPending || decline.isPending, queryError: query.error,
    approvalError: approve.error ?? decline.error, submit, submitDecline,
  }
}

export type ProposalApprovalState = ReturnType<typeof useProposalApproval>
