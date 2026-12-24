// One job: how each state, kind and link reads to a person, in the chosen language.

import type { GalaxyLinkKind, GalaxyState } from '@/api/galaxy'
import { useMessages } from '@/i18n'
import { galaxyMessages } from './messages'

const STATE_KEYS = {
  running: 'stateRunning', waiting: 'stateWaiting', gap: 'stateGap', ready: 'stateReady',
  approved: 'stateApproved', draft: 'stateDraft', idea: 'stateIdea', done: 'stateDone',
} as const satisfies Record<GalaxyState, string>

const KIND_KEYS = {
  project: 'kindProject', part: 'kindPart', outcome: 'kindOutcome', plan: 'kindPlan', task: 'kindTask',
  screen: 'kindScreen', table: 'kindTable', flow: 'kindFlow', technology: 'kindTechnology',
} as const

/** A link read from its start, and from its end. */
const LINK_KEYS = {
  needs: ['needs', 'neededBy'],
  serves: ['serves', 'servedBy'],
  leads_to: ['leadsTo', 'reachedFrom'],
  references: ['references', 'referencedBy'],
  builds: ['builds', 'builtBy'],
} as const satisfies Record<GalaxyLinkKind, readonly [string, string]>

export function useGalaxyWords() {
  const t = useMessages(galaxyMessages)
  return {
    state: (state: GalaxyState) => state in STATE_KEYS ? t(STATE_KEYS[state]) : state,
    // A kind this client does not know yet keeps its own name.
    kind: (kind: string) => kind in KIND_KEYS ? t(KIND_KEYS[kind as keyof typeof KIND_KEYS]) : kind.charAt(0).toUpperCase() + kind.slice(1),
    link: (kind: GalaxyLinkKind, end: 'from' | 'to') => kind in LINK_KEYS ? t(LINK_KEYS[kind][end === 'from' ? 0 : 1]) : t('linked'),
  }
}
