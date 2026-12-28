// @vitest-environment happy-dom
import i18next from 'i18next'
import { afterEach, beforeEach, expect, it } from 'vitest'
import en from '@/locales/en.json'
import languages from '@/locales/languages.json'
import { formatList, said, tr } from '.'
import { languageFor, startLanguage } from './language'

type Texts = Record<string, Record<string, string>>
const files = import.meta.glob<Texts>('../locales/*.json', { eager: true, import: 'default' })
const others = Object.keys(languages).filter(id => id !== 'en')
/** What Core says in English itself; a language adds what it translates. */
const OF_CORE = ['errors', 'catalog', 'said']
const FORM = /_(zero|one|two|few|many|other)$/
const marks = (text: string) => [...new Set(text.match(/\{\{\w+\}\}|<\/?\w+\/?>/g) ?? [])].sort()

it.each(others)('%s has every text, each with the names and elements it is given', id => {
  const texts = files[`../locales/${id}.json`]!
  const forms = new Intl.PluralRules(id).resolvedOptions().pluralCategories
  const wrong: string[] = []
  for (const [area, words] of Object.entries(en as Texts)) {
    if (OF_CORE.includes(area)) continue
    for (const [name, text] of Object.entries(words)) {
      const base = name.replace(FORM, '')
      const counted = name !== base && `${base}_other` in words
      const there = counted ? forms.map(form => texts[area]?.[`${base}_${form}`]) : [texts[area]?.[name]]
      // A form that fixes the number may say it in words.
      const need = marks(text).filter(mark => !counted || !/\{\{(count|installs|calls)\}\}/.test(mark))
      if (there.some(found => !found?.trim() && text.trim() !== '' || need.some(mark => !found!.includes(mark)) && !counted)) wrong.push(`${area}.${name}`)
    }
  }
  expect(wrong).toEqual([])
})

it('a saved choice wins, an unknown one falls back, and none is the computer’s own', () => {
  expect(languageFor('es')).toBe('es')
  expect(languageFor('ar-SA')).toBe('ar')
  expect(languageFor('xx')).toBe('en')
  expect(languageFor(null)).toBe('en')
})

beforeEach(() => localStorage.clear())
afterEach(async () => { await i18next.changeLanguage('en'); document.documentElement.removeAttribute('dir') })

it('Arabic opens right to left, counts in its own forms and keeps a name’s direction', async () => {
  localStorage.setItem('shadows.language', 'ar')
  await startLanguage()
  expect([document.documentElement.lang, document.documentElement.dir]).toEqual(['ar', 'rtl'])
  expect(tr('home.conversations', { count: 2 })).toBe('محادثتان')
  expect(tr('home.conversations', { count: 5 })).toBe('5 محادثات')
  expect(tr('home.conversations', { count: 11 })).toBe('11 محادثة')
  expect(tr('agents.remove2', { entry: 'npm/x' })).toContain('\u2068npm/x\u2069')
  expect(formatList(['أ', 'ب'])).toBe('أ وب')
  // Core's own sentence, and one it has never said.
  expect(said('feature/a is merged into main.')).toBe('دُمج \u2068feature/a\u2069 في \u2068main\u2069.')
  expect(said('Something new.')).toBe('Something new.')
})
