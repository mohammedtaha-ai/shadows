import type { WaitingItem } from '@/api/design'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { DecisionCard } from './decision-card'
import { MapProposalCard } from './map-proposal-card'
import { Decline } from '../decline'
import { designMessages } from '../design-messages'
import { proposalName } from './proposal-name'
import { RoadmapProposalCard } from './roadmap-proposal-card'
import { VisionProposalCard } from './vision-proposal-card'

import { ProposedBy } from './proposed-by'
import { waitingIdentity, waitingLabel } from './waiting-item'

/** The place of the item's own card in its conversation: words that did not arrive from here wait there too. */
const cardOf = (item: WaitingItem) => item.kind === 'decision' ? waitingIdentity(item) : `proposal:${item.id}`

export function WaitingCard({ item, projectId, waits, busy, onAccept, onDecline, onDeclined, onSkip }: {
  item: WaitingItem
  projectId: string
  /** It can still be answered; else only the reason of its refusal is left to send. */
  waits: boolean
  busy: boolean
  onAccept: () => void
  onDecline: () => Promise<boolean>
  onDeclined: () => void
  onSkip: () => void
}) {
  const t = useMessages(designMessages)
  const waivers = item.kind === 'map' && item.action === 'first' && item.waivers.length > 0
  const actions = <div className="flex flex-wrap gap-2">
    {waits && <Button size="sm" onClick={onAccept} disabled={busy}>{waivers ? t('acceptMapAndWaivers') : t('accept')}</Button>}
    <Button size="sm" variant="outline" onClick={onSkip} disabled={busy}>{t('skip')}</Button>
    <Decline threadId={item.thread_id ?? null} about={cardOf(item)} name={proposalName(item, t)} canDecline={waits} busy={busy}
      onDecline={onDecline} onDone={onDeclined} />
  </div>
  return <section className="space-y-2" aria-label={t('currentProposal')}>
    <h2 className="text-sm font-semibold">{waitingLabel(item, t)}</h2>
    <ProposedBy item={item} projectId={projectId} />
    {item.kind === 'vision' && <VisionProposalCard projectId={projectId} proposal={item} actions={actions} />}
    {item.kind === 'map' && <MapProposalCard projectId={projectId} proposal={item} actions={actions} />}
    {item.kind === 'roadmap' && <RoadmapProposalCard projectId={projectId} proposal={item} actions={actions} />}
    {item.kind === 'decision' && <DecisionCard decision={item} actions={actions} />}
  </section>
}
