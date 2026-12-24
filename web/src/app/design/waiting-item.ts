import type { WaitingItem } from '@/api/design'
import type { designMessages } from '../design-messages'

/** The translate function of the design catalog. */
export type Say = (key: keyof typeof designMessages.en, values?: Record<string, string | number>) => string

export const kindLabels = {
  decision: ['kindDecision1', 'kindDecisionN'],
  vision: ['kindVision1', 'kindVisionN'],
  map: ['kindMap1', 'kindMapN'],
  roadmap: ['kindRoadmap1', 'kindRoadmapN'],
} as const

export function waitingIdentity(item: WaitingItem) {
  return item.kind === 'decision' ? `decision:${item.id}:${item.version}` : `${item.kind}:${item.id}`
}

export function waitingLabel(item: WaitingItem, t: Say) {
  if (item.kind === 'decision') return t('decisionLabel', { id: item.id })
  return t({ vision: 'visionItem', map: 'mapChange', roadmap: 'roadmapChange' }[item.kind] as 'visionItem')
}
