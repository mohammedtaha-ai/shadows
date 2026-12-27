// One job: which language the app speaks, and loading its texts before anything is drawn.
import i18next from 'i18next'
import en from '@/locales/en.json'
import languages from '@/locales/languages.json'

export type Language = keyof typeof languages
/** Every language there is: a line in `languages.json` and a file beside it, no code. */
export const LANGUAGES = Object.entries(languages).map(([id, { name, direction }]) => ({ id: id as Language, name, direction }))

const TEXTS = import.meta.glob<Record<string, unknown>>(['../locales/*.json', '!../locales/en.json', '!../locales/languages.json'], { import: 'default' })
const KEPT = 'shadows.language'

void i18next.init({
  lng: 'en', fallbackLng: 'en', resources: { en: { translation: en } }, initAsync: false,
  interpolation: { escapeValue: false }, returnNull: false,
})

const known = (tag: string | null | undefined): Language | undefined => {
  const base = tag?.toLowerCase().split('-')[0]
  return LANGUAGES.find(({ id }) => id === base)?.id
}

/** What a saved choice means here: none is the computer's own language, where Shadows speaks it. */
export const languageFor = (saved: string | null | undefined): Language =>
  known(saved) ?? (saved == null ? (globalThis.navigator?.languages ?? []).map(known).find(id => id !== undefined) : undefined) ?? 'en'

function kept(): string | null {
  try { return localStorage.getItem(KEPT) } catch { return null }
}

export const activeLanguage = (): Language => i18next.language as Language
/** The locale numbers and dates are written in. */
export const activeLocale = (): string => languages[activeLanguage()].format

export const isRtl = (): boolean => languages[activeLanguage()].direction === 'rtl'

/** Loads the language kept from the last visit. Texts are read as modules load, so this runs before the app's are. */
export async function startLanguage(): Promise<void> {
  const language = languageFor(kept())
  const load = TEXTS[`../locales/${language}.json`]
  if (load) {
    try {
      i18next.addResourceBundle(language, 'translation', await load())
      await i18next.changeLanguage(language)
    } catch { /* The English texts are already here. */ }
  }
  document.documentElement.lang = activeLanguage()
  document.documentElement.dir = languages[activeLanguage()].direction
}

/** Moves the app to the person's saved choice, by one reload; false when it already speaks it. */
export function followLanguage(saved: string | null): boolean {
  try {
    if (saved === null) localStorage.removeItem(KEPT)
    else localStorage.setItem(KEPT, saved)
  } catch { return false }
  if (languageFor(kept()) === activeLanguage()) return false
  window.location.reload()
  return true
}
