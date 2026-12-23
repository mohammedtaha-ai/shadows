import type { Locale } from './locale'

/** English and Arabic text under one shared set of keys. */
export type Messages<K extends string> = Record<Locale, Record<K, string>>

/** Returns the catalog unchanged; a missing Arabic key fails type checking. */
export function defineMessages<K extends string>(catalog: { en: Record<K, string>; ar: Record<K, string> }): Messages<K> {
  return catalog
}

/** Fills each `{name}` placeholder; unknown placeholders stay as written. */
export function interpolate(text: string, values?: Record<string, string | number>): string {
  if (!values) return text
  return text.replace(/\{(\w+)\}/g, (whole, name: string) => (Object.hasOwn(values, name) ? String(values[name]) : whole))
}
