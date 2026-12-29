import { tr } from '@/i18n'
import { capabilities } from '@/desktop'
import { type DesktopSectionId, visibleDesktopSettingsSections } from '@/app/desktop'

export type SectionId = 'account' | 'general' | 'providers' | 'role-models' | 'voice' | 'clis' | 'agents' | 'external-agents' | 'code' | 'usage' | 'advanced' | 'window' | DesktopSectionId
export type SectionGroup = 'General' | 'Agents & models' | 'Code' | 'Desktop' | 'More'
export const GROUPS: readonly SectionGroup[] = ['General', 'Agents & models', 'Code', 'Desktop', 'More']
export const GROUP_NAMES: Record<SectionGroup, string> = {
  General: tr('settings.groupGeneral'), 'Agents & models': tr('settings.agentsModels'), Code: tr('settings.groupCode'), Desktop: tr('settings.groupDesktop'), More: tr('settings.groupMore'),
}

interface Section {
  readonly id: SectionId
  readonly label: string
  readonly group: SectionGroup
  /** What a person may type looking for it. */
  readonly words?: readonly string[]
}

const SECTIONS: Section[] = [
  { id: 'general', label: tr('settings.appearanceLanguage'), group: 'General', words: ['theme', 'dark', 'light', 'general'] },
  { id: 'account', label: tr('settings.account'), group: 'General', words: ['name', 'you', tr('settings.signIn')] },
  { id: 'providers', label: tr('settings.providers'), group: 'Agents & models', words: ['key', 'model', 'api'] },
  { id: 'role-models', label: tr('settings.whoRunsOnWhat'), group: 'Agents & models', words: ['default', 'model', 'planner', 'designer', 'executor', 'role'] },
  { id: 'voice', label: tr('settings.voice'), group: 'Agents & models', words: ['speech', 'microphone', 'speak', tr('settings.readAloud'), 'tts'] },
  { id: 'clis', label: tr('settings.claudeCodeCodex'), group: 'Agents & models', words: ['cli', 'limits', 'harness'] },
  { id: 'agents', label: tr('settings.aylulAgents'), group: 'Agents & models' },
  { id: 'external-agents', label: tr('settings.externalAgents'), group: 'Agents & models', words: ['mcp', 'hooks', 'connect'] },
  { id: 'code', label: tr('settings.indexLanguageServers'), group: 'Code', words: ['lsp', 'code'] },
  { id: 'usage', label: tr('settings.usage'), group: 'More', words: ['tokens', 'cost'] },
  { id: 'advanced', label: tr('settings.advanced'), group: 'More', words: ['daemon', 'reset', 'layout'] },
]

export function visibleSections(): readonly Section[] {
  const [more, rest] = [SECTIONS.filter(section => section.group === 'More'), SECTIONS.filter(section => section.group !== 'More')]
  const window: Section[] = capabilities.windowPreferences ? [{ id: 'window', label: tr('settings.windowStartup'), group: 'Desktop', words: ['tray', 'login'] }] : []
  return [...rest, ...window, ...visibleDesktopSettingsSections(), ...more]
}

/** The library was a settings section; its address still opens it, where it now lives. */
export const LIBRARY_SECTION = 'plugins'

export function readSettingsSearch(search: Record<string, unknown>): { settings?: SectionId; agent?: string } {
  if (search.settings === LIBRARY_SECTION) return { settings: LIBRARY_SECTION as SectionId, agent: undefined }
  const settings = search.settings === undefined ? undefined :
    visibleSections().find(section => section.id === search.settings)?.id ?? 'general'
  return { settings, agent: settings === 'agents' && typeof search.agent === 'string' ? search.agent : undefined }
}
