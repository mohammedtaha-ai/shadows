import { DirectionProvider } from '@base-ui/react/direction-provider'
import { useQuery } from '@tanstack/react-query'
import { useEffect, useMemo, useState, type ReactNode } from 'react'
import { personQuery } from '@/api/person'
import { directionOf, normalizeLocale, type Locale } from './locale'
import { LocaleContext } from './context'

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
  // The desktop connection form appears before the profile API is reachable.
  useEffect(() => {
    if (!person.data) return
    try { localStorage.setItem('shadows.startupLanguage', normalizeLocale(person.data.language)) } catch { /* Optional startup hint. */ }
  }, [person.data])
  const value = useMemo(() => ({ locale, direction, preview }), [locale, direction])
  return <LocaleContext.Provider value={value}>
    <DirectionProvider direction={direction}>{children}</DirectionProvider>
  </LocaleContext.Provider>
}
