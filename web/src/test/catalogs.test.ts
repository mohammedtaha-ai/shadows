import { expect, it } from 'vitest'

const modules = import.meta.glob('../app/**/*messages.ts', { eager: true })

it('keeps Arabic labels and interpolation fields in sync with English', () => {
  const fields = (s: string) => (s.match(/\{\w+\}/g) ?? []).sort()
  expect(Object.keys(modules).length).toBeGreaterThanOrEqual(21)
  for (const [file, mod] of Object.entries(modules)) {
    const catalogs = Object.values(mod as Record<string, unknown>).filter(
      (v): v is Record<'en' | 'ar', Record<string, string>> =>
        typeof v === 'object' && v !== null && 'en' in v && 'ar' in v,
    )
    expect(catalogs.length, file).toBeGreaterThan(0)
    for (const { en, ar } of catalogs) {
      expect(Object.keys(ar).sort(), file).toEqual(Object.keys(en).sort())
      for (const [key, text] of Object.entries(en)) {
        const name = file + ' / ' + key
        const translated = ar[key] ?? ''
        expect.soft(translated.trim(), name).not.toBe('')
        // Arabic singular and dual nouns can carry the count without a numeral.
        const implicit = /^(?:(?:read|edit|delete|move|search|execute|fetch|other|files)Two|(?:mapProposalAwaits|model|files|diffSummary|mapLink|mapTask|progress)One|moreLanguage|spentCall)$/.test(key)
        const required = fields(text).filter(field =>
          !implicit || !['{n}', '{count}'].includes(field) || translated.includes(field),
        )
        expect.soft(fields(translated), name).toEqual(required)
      }
    }
  }
})
