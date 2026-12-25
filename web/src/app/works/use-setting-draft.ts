// One job: one field of a setting while it is typed: it outlives a reload, and follows the saved value once it equals it.

import { useState } from 'react'
import { readWords, writeWords } from '../kept-words'

export interface SettingDraft {
  readonly text: string
  readonly changed: boolean
  write: (text: string) => void
  /** Saved, or let go: the field shows what is saved. */
  settle: () => void
}

export function useSettingDraft(place: string, saved: string): SettingDraft {
  const [draft, setDraft] = useState<string | null>(() => readWords(place)?.text ?? null)
  const keep = (text: string | null) => {
    setDraft(text)
    writeWords(place, { text: text ?? '' })
  }
  return {
    text: draft ?? saved, changed: draft !== null && draft !== saved,
    write: text => keep(text === saved ? null : text), settle: () => keep(null),
  }
}
