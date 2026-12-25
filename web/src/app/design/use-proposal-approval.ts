import { useMutation, useQuery, useQueryClient, type UseQueryOptions } from '@tanstack/react-query'
import { useRef } from 'react'
import { type Attempt, attemptFor } from '@/api/command-id'
import { designKeys, type MapProposal, type RoadmapProposal, type VisionProposal } from '@/api/design'
import { useMessages } from '@/i18n'
import { designMessages } from '../design-messages'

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
  const t = useMessages(designMessages)
  const client = useQueryClient()
  const query = useQuery({ ...proposalsQuery, enabled: proposalId !== null })
  const attempt = useRef<Attempt | null>(null)
  const approve = useMutation({
    mutationFn: (sent: { proposalId: string; commandId: string }) =>
      approveProposal(projectId, sent.proposalId, sent.commandId),
    // Until the card shows the answer its buttons stay off: pressed again they would ask anew.
    onSuccess: () => {
      attempt.current = null
      return client.invalidateQueries({ queryKey: designKeys.all(projectId) })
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
  const status = live?.status === 'Approved' ? `${t('approved')}${approvedSuffix?.(live) ?? ''}`
    : live?.status === 'Declined' ? t('declined')
    : live?.withdrawn_at != null ? t('withdrawn')
    : live?.status === 'Superseded' ? t('superseded')
    : live?.outdated ? (external ? t('outdatedAgent') : t('outdatedPlanner'))
    : live?.status === 'Pending' ? t('pending')
    : query.isPending ? t('loadingStatus') : t('statusUnavailable')
  const submit = () => {
    if (proposalId === null) return
    attempt.current = attemptFor(attempt.current, { projectId, proposalId })
    approve.mutate({ proposalId, commandId: attempt.current.commandId })
  }
  /** Answers whether Core declined it. */
  const submitDecline = (): Promise<boolean> => {
    if (proposalId === null || declineProposal === undefined) return Promise.resolve(false)
    declineAttempt.current = attemptFor(declineAttempt.current, { projectId, proposalId, decline: true })
    return decline.mutateAsync({ proposalId, commandId: declineAttempt.current.commandId }).then(() => true, () => false)
  }
  return {
    projectId, proposalId, status, approved: live?.status === 'Approved', approvedBy: live?.approved_by,
    connectionId: live?.connection_id,
    canApprove: live?.status === 'Pending' && !live.outdated && query.error === null,
    canDecline: declineProposal !== undefined && live?.status === 'Pending' && query.error === null,
    isPending: approve.isPending || decline.isPending, approving: approve.isPending, queryError: query.error,
    approvalError: approve.error ?? decline.error, submit, submitDecline,
  }
}

export type ProposalApprovalState = ReturnType<typeof useProposalApproval>
