// One job: the texts a person reads, by key. They live in `src/locales/<language>.json`, never in the code.
import i18next from 'i18next'
import { cloneElement, type ReactElement } from 'react'
import type en from '@/locales/en.json'
import { activeLocale, isRtl } from './language'

type Texts = typeof en
type Whole<K extends string> = K extends `${infer Base}_${'zero' | 'one' | 'two' | 'few' | 'many' | 'other'}` ? Base : K
/** `area.name`; a text that counts is written once per plural form and named without the form. */
export type TextKey = { [Area in keyof Texts & string]: `${Area}.${Whole<keyof Texts[Area] & string>}` }[keyof Texts & string]
type Values = Readonly<Record<string, string | number | null | undefined>>

/** A name or path inside a right-to-left sentence keeps its own direction. */
function given(values: Values | undefined): Values {
  if (values === undefined || !isRtl()) return { ...values }
  return Object.fromEntries(Object.entries(values).map(([name, value]) => [name, typeof value === 'string' ? `\u2068${value}\u2069` : value]))
}

/** The text of `key`; `count` picks the plural form the language needs. */
export const tr = (key: TextKey, values?: Values): string => i18next.t(key, given(values))

/** A text with elements inside it: `<name>…</name>` puts the text between in `parts.name`, and `<name/>`
 * is `parts.name` as it stands. The words' order belongs to each language. */
export function Rich({ text, values, parts }: { text: TextKey; values?: Values; parts: Record<string, ReactElement> }) {
  const whole = i18next.t(text, { ...values, skipInterpolation: true })
  const fill = (piece: string) => i18next.services.interpolator.interpolate(piece, given(values), i18next.language, {})
  return Array.from(whole.matchAll(/<(\w+)>(.*?)<\/\1>|<(\w+)\/>|(?:(?!<\w+\/?>).)+/gs), ([piece, around, inside, alone], index) => {
    const part = parts[around ?? alone ?? '']
    if (part === undefined) return fill(piece)
    return around === undefined ? cloneElement(part, { key: index }) : cloneElement(part, { key: index }, fill(inside ?? ''))
  })
}

/** The text of a key made from data, such as an error code; undefined when no language has one. */
export const trIfKnown = (area: keyof Texts & string, name: string): string | undefined => {
  const key = `${area}.${name}`
  return i18next.exists(key) ? i18next.t(key) : undefined
}

/** A value Core names, such as `create` or `Draft`, as the person reads it; an unknown one as Core wrote it. */
export const word = (value: string): string => trIfKnown('words', value) ?? value

let patterns: { language: string; known: { reads: RegExp; names: string[]; text: string }[] } | undefined
/** A sentence Core wrote in English, in the person's language where `said` in its file has that sentence. */
export function said(sentence: string): string {
  if (patterns?.language !== i18next.language) {
    const texts = (i18next.getResourceBundle(i18next.language, 'translation') as { said?: Record<string, string> } | undefined)?.said ?? {}
    patterns = { language: i18next.language, known: Object.entries(texts).map(([english, text]) => {
      const pieces = english.split(/\{\{(\w+)\}\}/)
      return { text, names: pieces.filter((_, at) => at % 2 === 1),
        reads: new RegExp(`^${pieces.map((piece, at) => at % 2 === 1 ? '(.+?)' : piece.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('')}$`, 's') }
    }) }
  }
  for (const { reads, names, text } of patterns.known) {
    const found = reads.exec(sentence)
    if (found) return i18next.services.interpolator.interpolate(text, given(Object.fromEntries(names.map((name, at) => [name, found[at + 1]!]))), i18next.language, {})
  }
  return sentence
}

/** What Core ships with an English text of its own, by its id: a translation where the language has one. */
export const shipped = (id: string, english: string): string => trIfKnown('catalog', id) ?? english

export const formatNumber = (value: number, options?: Intl.NumberFormatOptions): string => value.toLocaleString(activeLocale(), options)
export const formatDate = (value: Date | number, options: Intl.DateTimeFormatOptions): string => new Date(value).toLocaleString(activeLocale(), options)
/** "A, B and C", as the language joins them. */
export const formatList = (items: readonly string[]): string => new Intl.ListFormat(activeLocale(), { type: 'conjunction' }).format(items)
