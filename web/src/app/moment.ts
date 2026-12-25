// One job: a moment in the reader's own words, its date always with its time.

import { useCallback } from 'react'
import { useLocale } from '@/i18n'

/** English follows the browser's own region. A value that is no date stays as it came. */
export function useMoment(): (value: string | number) => string {
  const { locale } = useLocale()
  return useCallback((value) => {
    const at = new Date(value)
    return Number.isNaN(at.getTime()) ? String(value)
      : at.toLocaleString(locale === 'en' ? undefined : locale, { dateStyle: 'medium', timeStyle: 'short' })
  }, [locale])
}
