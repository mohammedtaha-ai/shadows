export type Locale = 'ar' | 'en'
export type Direction = 'rtl' | 'ltr'

/** Arabic for `ar` or any `ar-*` tag; English for everything else. */
export function normalizeLocale(language: string | null | undefined): Locale {
  const tag = (language ?? '').trim().toLowerCase()
  return tag === 'ar' || tag.startsWith('ar-') ? 'ar' : 'en'
}

export function directionOf(locale: Locale): Direction {
  return locale === 'ar' ? 'rtl' : 'ltr'
}
