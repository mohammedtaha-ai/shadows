// One job: a proposal in one line, as its card heads it, for a message that has to name it.

import type { MapProposal, RoadmapProposal, VisionProposal, WaitingItem } from '@/api/design'
import { itemLabel } from './vision-fields'
import type { Say } from './waiting-item'

type Vision = Pick<VisionProposal, 'action' | 'field' | 'item_id' | 'text' | 'old_text'>
type Map = Pick<MapProposal, 'action' | 'parts'>
type Roadmap = Pick<RoadmapProposal, 'action' | 'outcomes' | 'old'>

const LONGEST = 160
const short = (text: string) => text.length <= LONGEST ? text : `${text.slice(0, LONGEST).trimEnd()}…`
const named = (heading: string, what: readonly string[]) => what.length === 0 ? heading : `${heading}: ${short(what.join(' · '))}`

export function visionHeading({ action, field, item_id: id }: Vision, t: Say): string {
  const verb = t({ add: 'actionAdd', edit: 'actionEdit', remove: 'actionRemove' }[action] as 'actionAdd')
  return `${verb} ${itemLabel(field, t)}${id ? ` · ${id}` : ''}`
}

export const mapHeading = (action: MapProposal['action'], t: Say) =>
  t(({ first: 'firstMap', add: 'addPart', change: 'changePart' } as const)[action])

export const roadmapHeading = (action: RoadmapProposal['action'], t: Say) =>
  t(({ first: 'firstRoadmap', add: 'addOutcome', change: 'changeOutcome', remove: 'removeOutcome' } as const)[action])

export const visionName = (proposal: Vision, t: Say) =>
  named(visionHeading(proposal, t), [(proposal.action === 'remove' ? proposal.old_text : proposal.text) ?? ''].filter(Boolean))

export const mapName = ({ action, parts }: Map, t: Say) => named(mapHeading(action, t), parts.map(part => part.content.title))

export const roadmapName = ({ action, outcomes, old }: Roadmap, t: Say) =>
  named(roadmapHeading(action, t), outcomes.length > 0 ? outcomes.map(outcome => outcome.content.title) : old ? [old.title] : [])

export const decisionName = ({ id, version, title }: { id: string; version: number; title: string }) => `${id} · v${version} · ${title}`

export function proposalName(item: WaitingItem, t: Say): string {
  switch (item.kind) {
    case 'decision': return decisionName(item)
    case 'vision': return visionName(item, t)
    case 'map': return mapName(item, t)
    case 'roadmap': return roadmapName(item, t)
  }
}
