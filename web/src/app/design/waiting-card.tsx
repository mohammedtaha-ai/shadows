import { tr } from '@/i18n'
import type { WaitingProposal } from '@/api/design'
import { Button } from '@/components/ui/button'
import { DecisionCard } from './decision-card'
import { MapProposalCard } from './map-proposal-card'
import { RoadmapProposalCard } from './roadmap-proposal-card'
import { VisionProposalCard } from './vision-proposal-card'

import { ProposedBy } from './proposed-by'
import { waitingLabel } from './waiting-item'

export function WaitingCard({ item, projectId, busy, onAccept, onDecline, onSkip }: {
  item: WaitingProposal
  projectId: string
  busy: boolean
  onAccept: () => void
  onDecline: () => void
  onSkip: () => void
}) {
  const waivers = item.kind === 'map' && item.action === 'first' && item.waivers.length > 0
  const actions = <div className="flex flex-wrap gap-2">
    <Button size="sm" onClick={onAccept} disabled={busy}>{waivers ? tr('design.acceptMapAndWaivers') : tr('design.accept')}</Button>
    <Button size="sm" variant="outline" onClick={onSkip} disabled={busy}>{tr('design.skip')}</Button>
    <Button size="sm" variant="outline" onClick={onDecline} disabled={busy}>{tr('design.decline')}</Button>
  </div>
  return <section className="space-y-2" aria-label={tr('design.currentProposal')}>
    <h2 className="text-sm font-semibold">{waitingLabel(item)}</h2>
    <ProposedBy item={item} projectId={projectId} />
    {item.kind === 'vision' && <VisionProposalCard projectId={projectId} proposal={item} actions={actions} />}
    {item.kind === 'map' && <MapProposalCard projectId={projectId} proposal={item} actions={actions} />}
    {item.kind === 'roadmap' && <RoadmapProposalCard projectId={projectId} proposal={item} actions={actions} />}
    {item.kind === 'decision' && <DecisionCard decision={item} actions={actions} />}
  </section>
}
