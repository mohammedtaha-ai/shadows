// One job: the fixed names Core sends in English (a stage, a mode, a role, an effort) in the chosen language.
//
// English shows Core's own words, so they have one source. Another language goes by the id, and an id this
// client does not know keeps the words Core gave it. A model's name is a name: it never passes here.

import { useMemo } from 'react'
import { useLocale, useMessages } from '@/i18n'
import { settingNamesMessages } from './setting-names-messages'

const KNOWN = {
  stage: { idea: 'idea', vision: 'vision', map: 'map', roadmap: 'roadmap', plans: 'plans' },
  /** What a stage still lacks: the vision's fields. A mandatory part's name is the project's own. */
  field: { purpose: 'purpose', users: 'users', goals: 'goals', boundaries: 'boundaries', technical_direction: 'technicalDirection' },
  mode: { acceptEdits: 'acceptEdits', auto: 'auto', ask: 'ask', 'read-only': 'readOnly' },
  modeAbout: { acceptEdits: 'acceptEditsAbout', auto: 'autoAbout', ask: 'askAbout', 'read-only': 'readOnlyAbout' },
  role: { planner: 'planner', ui_ux: 'uiUx' },
  effort: {
    default: 'default', none: 'none', minimal: 'minimal', low: 'low', medium: 'medium', high: 'high', xhigh: 'xhigh', max: 'max',
  },
} as const satisfies Record<string, Record<string, keyof typeof settingNamesMessages.en>>

export type SettingKind = keyof typeof KNOWN

export function useSettingNames() {
  const { locale } = useLocale()
  const t = useMessages(settingNamesMessages)
  return useMemo(() => {
    /** `given` is what Core calls it; the id itself when Core gave no words. */
    const name = (kind: SettingKind, id: string, given: string = id): string => {
      const known: Record<string, keyof typeof settingNamesMessages.en> = KNOWN[kind]
      return locale === 'en' || !Object.hasOwn(known, id) ? given : t(known[id]!)
    }
    return {
      name,
      /** The same choices, each under its name here. */
      named: <T extends { id: string; label: string }>(kind: SettingKind, choices: readonly T[]): T[] =>
        choices.map(choice => ({ ...choice, label: name(kind, choice.id, choice.label) })),
      /** What a stage still lacks, as one line. */
      lacking: (items: readonly string[]) => items.map(item => name('field', item)).join(locale === 'ar' ? '، ' : ', '),
    }
  }, [locale, t])
}
