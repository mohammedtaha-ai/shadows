import { expect, it } from 'vitest'
import { byLanguage } from './by-language'

const cut = (text: string) => byLanguage(text).map(part => `${part.language}: ${part.text}`)

it.each([
  ['سأفتح ملف use-talk.ts ثم أشغّل cargo test.', ['ar: سأفتح ملف', 'en: use-talk.ts', 'ar: ثم أشغّل', 'en: cargo test.']],
  ['راجعتُ الـcommit الأخير', ['ar: راجعتُ الـ', 'en: commit', 'ar: الأخير']],
  ['The word «مرحبًا» means hello', ['en: The word', 'ar: «مرحبًا»', 'en: means hello']],
  ['نجح 12 اختبارًا من 14 في Opus 5.5', ['ar: نجح 12 اختبارًا من 14 في', 'en: Opus 5.5']],
  ['3 files changed', ['en: 3 files changed']],
  ['(1) الخطوة الأولى', ['ar: (1) الخطوة الأولى']],
  ['المتغيّر x أكبر', ['ar: المتغيّر x أكبر']],
  ['Run it now.', ['en: Run it now.']],
  ['42', ['en: 42']],
])('cuts %s where the language changes', (text, parts) => {
  expect(cut(text)).toEqual(parts)
})
