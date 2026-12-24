import { createContext, useContext } from 'react'
import type { Direction, Locale } from './locale'

export type LocaleState = { locale: Locale; direction: Direction; preview: (locale: Locale | null) => void }

const fallback: LocaleState = { locale: 'en', direction: 'ltr', preview: () => {} }
export const LocaleContext = createContext<LocaleState>(fallback)

export function useLocale(): LocaleState {
  return useContext(LocaleContext)
}
