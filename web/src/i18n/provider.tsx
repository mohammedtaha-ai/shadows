import { useQuery } from '@tanstack/react-query'
import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from 'react'
import { personQuery } from '@/api/person'
import { directionOf, normalizeLocale, type Direction, type Locale } from './locale'

export type LocaleState = { locale: Locale; direction: Direction; preview: (locale: Locale | null) => void }

const fallback: LocaleState = { locale: 'en', direction: 'ltr', preview: () => {} }
const LocaleContext = createContext<LocaleState>(fallback)

/** Follows the saved person language and sets lang and dir on the document. */
export function I18nProvider({ children }: { children: ReactNode }) {
  const person = useQuery(personQuery)
  const [previewed, preview] = useState<Locale | null>(null)
  const locale = previewed ?? normalizeLocale(person.data?.language)
  const direction = directionOf(locale)
  useEffect(() => {
    document.documentElement.lang = locale
    document.documentElement.dir = direction
  }, [locale, direction])
  const value = useMemo(() => ({ locale, direction, preview }), [locale, direction])
  return <LocaleContext.Provider value={value}>{children}</LocaleContext.Provider>
}

export function useLocale(): LocaleState {
  return useContext(LocaleContext)
}
