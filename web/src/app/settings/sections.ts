import { capabilities } from '@/desktop'
import { type DesktopSectionId, visibleDesktopSettingsSections } from '@/app/desktop'

export type SectionId = 'account' | 'general' | 'notifications' | 'providers' | 'voice' | 'clis' | 'agents' | 'external-agents' | 'permissions' | 'code' | 'usage' | 'advanced' | 'window' | DesktopSectionId
export type SectionGroup = 'General' | 'Agents & models' | 'Code' | 'Desktop' | 'More'
export const GROUPS: readonly SectionGroup[] = ['General', 'Agents & models', 'Code', 'Desktop', 'More']

interface Section {
  readonly id: SectionId
  readonly label: string
  readonly group: SectionGroup
  /** What a person may type looking for it. */
  readonly words?: readonly string[]
}

const SECTIONS: Section[] = [
  { id: 'general', label: 'Appearance & language', group: 'General', words: ['theme', 'dark', 'light', 'general'] },
  { id: 'account', label: 'Account', group: 'General', words: ['name', 'you', 'sign in'] },
  { id: 'notifications', label: 'Notifications', group: 'General', words: ['alert', 'notify', 'tell me'] },
  { id: 'providers', label: 'Providers', group: 'Agents & models', words: ['key', 'model', 'api'] },
  { id: 'voice', label: 'Voice', group: 'Agents & models', words: ['speech', 'microphone', 'speak', 'read aloud', 'tts'] },
  { id: 'clis', label: 'Claude Code & Codex', group: 'Agents & models', words: ['cli', 'limits', 'harness'] },
  { id: 'agents', label: 'AYLUL agents', group: 'Agents & models' },
  { id: 'external-agents', label: 'External agents', group: 'Agents & models', words: ['mcp', 'hooks', 'connect'] },
  { id: 'permissions', label: 'Lasting permissions', group: 'Agents & models', words: ['allow', 'always', 'approve', 'withdraw', 'ask'] },
  { id: 'code', label: 'Index & language servers', group: 'Code', words: ['lsp', 'code'] },
  { id: 'usage', label: 'Usage', group: 'More', words: ['tokens', 'cost'] },
  { id: 'advanced', label: 'Advanced', group: 'More', words: ['daemon', 'reset', 'layout'] },
]

export function visibleSections(): readonly Section[] {
  const [more, rest] = [SECTIONS.filter(section => section.group === 'More'), SECTIONS.filter(section => section.group !== 'More')]
  const window: Section[] = capabilities.windowPreferences ? [{ id: 'window', label: 'Window & startup', group: 'Desktop', words: ['tray', 'login'] }] : []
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
