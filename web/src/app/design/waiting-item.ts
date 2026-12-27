import { type TextKey, tr } from '@/i18n'
import type { WaitingItem, WaitingProposal } from '@/api/design'

export function isProposal(item: WaitingItem): item is WaitingProposal {
  return item.kind !== 'exception'
}

export const kindCounts: Record<WaitingProposal['kind'], TextKey> = {
  decision: 'design.decisionCount', vision: 'design.visionItems', map: 'design.mapChanges', roadmap: 'design.roadmapChanges',
}

export function waitingIdentity(item: WaitingItem) {
  return item.kind === 'decision' ? `decision:${item.id}:${item.version}` : `${item.kind}:${item.id}`
}

export function waitingLabel(item: WaitingItem) {
  if (item.kind === 'decision') return tr('design.decisionNumber', { id: item.id })
  return { vision: tr('design.visionItem'), map: tr('design.mapChange'), roadmap: tr('design.roadmapChange'), exception: tr('design.exceptionToTheStructure') }[item.kind]
}
