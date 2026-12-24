import type { WaitingItem, WaitingProposal } from '@/api/design'

export function isProposal(item: WaitingItem): item is WaitingProposal {
  return item.kind !== 'exception'
}

export const kindLabels = {
  decision: ['decision', 'decisions'],
  vision: ['vision item', 'vision items'],
  map: ['map change', 'map changes'],
  roadmap: ['roadmap change', 'roadmap changes'],
} as const

export function waitingIdentity(item: WaitingItem) {
  return item.kind === 'decision' ? `decision:${item.id}:${item.version}` : `${item.kind}:${item.id}`
}

export function waitingLabel(item: WaitingItem) {
  if (item.kind === 'decision') return `Decision ${item.id}`
  return { vision: 'Vision item', map: 'Map change', roadmap: 'Roadmap change', exception: 'Exception to the structure' }[item.kind]
}
