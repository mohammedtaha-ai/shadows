import type { ReactNode } from 'react'
import { panelVariants } from '@/components/ui/panel'
import { useProposalApproval } from './use-proposal-approval'
import { ProposalApproval } from './proposal-approval'
import type { ThreadEntry } from '@/api/threads'
import { approveVisionProposal, declineVisionProposal, type VisionProposal } from '@/api/design'
import { visionProposalsQuery } from '@/api/design'
import { visionHeading, visionName } from './proposal-name'
import { VISION_FIELDS } from './vision-fields'
import { useMessages } from '@/i18n'
import { designMessages } from '../design-messages'

type Snapshot = Pick<VisionProposal, 'id' | 'action' | 'field' | 'item_id' | 'text' | 'old_text'>
function proposed(entry: ThreadEntry): Snapshot | null {
  const c = entry.card
  if (!c || typeof c.id !== 'string' || !['add', 'edit', 'remove'].includes(String(c.action)) ||
      !VISION_FIELDS.includes(c.field as Snapshot['field'])) return null
  for (const key of ['item_id', 'text', 'old_text']) {
    if (c[key] !== null && c[key] !== undefined && typeof c[key] !== 'string') return null
  }
  return c as unknown as Snapshot
}

// A card draws a conversation entry's snapshot, or a live external proposal row (no conversation).
export function VisionProposalCard({ entry, proposal, projectId, actions }: {
  entry?: ThreadEntry; proposal?: VisionProposal; projectId: string; actions?: ReactNode
}) {
  const t = useMessages(designMessages)
  const snapshot = proposal ?? (entry ? proposed(entry) : null)
  const approval = useProposalApproval({
    projectId, proposalId: actions === undefined ? (snapshot?.id ?? null) : null,
    proposalsQuery: visionProposalsQuery(projectId), approveProposal: approveVisionProposal, declineProposal: declineVisionProposal, external: proposal !== undefined,
    approvedSuffix: live => live.item_id ? ` · ${live.item_id}` : '',
  })
  if (snapshot === null) return <p dir="auto">{entry?.body}</p>
  return <article
    data-vision-proposal={snapshot.id}
    className={panelVariants({ className: 'space-y-3' })}
  >
    <h3 className="text-sm font-semibold text-foreground">{visionHeading(snapshot, t)}</h3>
    {snapshot.action === 'edit' && (
      <del
        dir="auto"
        className="block rounded-lg bg-destructive/10 px-2.5 py-1.5 whitespace-pre-wrap text-muted-foreground"
      >
        {snapshot.old_text}
      </del>
    )}
    <p dir="auto" className="whitespace-pre-wrap text-sm text-foreground">
      {snapshot.action === 'remove' ? snapshot.old_text : snapshot.text}
    </p>
    {actions ?? <ProposalApproval
      approval={approval}
      threadId={(entry ?? proposal)?.thread_id ?? null}
      name={visionName(snapshot, t)}
      buttonLabel={t('approve')}
      textClass="text-xs text-muted-foreground"
    />}
  </article>
}
