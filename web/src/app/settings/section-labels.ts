// One job: what a settings section or group is called, in the chosen language.
import { useMessages } from '@/i18n'
import { codeMessages } from './code-messages'
import { settingsMessages } from './messages'
import type { SectionGroup } from './sections'

const SECTION_KEYS = {
  account: 'sectionAccount', general: 'sectionGeneral', notifications: 'sectionNotifications', providers: 'sectionProviders', voice: 'sectionVoice', clis: 'sectionClis', agents: 'sectionAgents',
  'external-agents': 'sectionExternalAgents', permissions: 'sectionPermissions', code: 'sectionCode', usage: 'sectionUsage', advanced: 'sectionAdvanced',
  window: 'sectionWindow',
} as const
const DESKTOP_KEYS = { character: 'sectionCharacter', core: 'sectionCore' } as const
const GROUP_KEYS = {
  General: 'groupGeneral', 'Agents & models': 'groupAgents', Code: 'groupCode', Desktop: 'groupDesktop', More: 'groupMore',
} as const satisfies Record<SectionGroup, string>

export function useSectionLabels() {
  const t = useMessages(settingsMessages)
  const c = useMessages(codeMessages)
  return {
    section: (section: { id: string; label: string }) => section.id in SECTION_KEYS ? t(SECTION_KEYS[section.id as keyof typeof SECTION_KEYS])
      : section.id in DESKTOP_KEYS ? c(DESKTOP_KEYS[section.id as keyof typeof DESKTOP_KEYS]) : section.label,
    group: (group: SectionGroup) => t(GROUP_KEYS[group]),
  }
}
