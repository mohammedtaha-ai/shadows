import { type TextKey, tr } from '@/i18n'
import type { ReactNode } from 'react'
import { panelVariants } from '@/components/ui/panel'
import { useProposalApproval } from './use-proposal-approval'
import { ProposalApproval } from './proposal-approval'
import type { ThreadEntry } from '@/api/threads'
import { approveVisionProposal, declineVisionProposal, type VisionProposal } from '@/api/design'
import { visionProposalsQuery } from '@/api/design'
import { VISION_FIELDS } from './vision-fields'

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
/** Whole phrases: which word leads differs between languages. */
const CHANGE = {
  add: { purpose: 'design.addPurpose', users: 'design.addUsers', goals: 'design.addGoals', boundaries: 'design.addBoundaries', technical_direction: 'design.addTechnical_direction' },
  edit: { purpose: 'design.editPurpose', users: 'design.editUsers', goals: 'design.editGoals', boundaries: 'design.editBoundaries', technical_direction: 'design.editTechnical_direction' },
  remove: { purpose: 'design.removePurpose', users: 'design.removeUsers', goals: 'design.removeGoals', boundaries: 'design.removeBoundaries', technical_direction: 'design.removeTechnical_direction' },
} as const satisfies Record<string, Record<string, TextKey>>

export function VisionProposalCard({ entry, proposal, projectId, actions }: {
  entry?: ThreadEntry; proposal?: VisionProposal; projectId: string; actions?: ReactNode
}) {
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
    <h3 className="text-sm font-semibold text-foreground">
      {tr(CHANGE[snapshot.action][snapshot.field])}{snapshot.item_id ? ` · ${snapshot.item_id}` : ''}
    </h3>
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
      buttonLabel={tr('design.approve')}
      textClass="text-xs text-muted-foreground"
    />}
  </article>
}
