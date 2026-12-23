import { expect, it } from 'vitest'
import { directionOf, normalizeLocale } from './locale'

it('normalizeLocale accepts ar and ar-* only', () => {
  expect(normalizeLocale('ar')).toBe('ar')
  expect(normalizeLocale('AR-SA')).toBe('ar')
  for (const value of [null, undefined, '', 'en', 'en-US', 'fr', 'arx']) expect(normalizeLocale(value)).toBe('en')
})

it('directionOf maps ar to rtl and en to ltr', () => {
  expect(directionOf('ar')).toBe('rtl')
  expect(directionOf('en')).toBe('ltr')
})
