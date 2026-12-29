// One job: what the app imports for its texts: every function of `texts.ts`, and `Rich` for a text with elements in it.
import i18next from 'i18next'
import { cloneElement, type ReactElement } from 'react'
import { given, type TextKey, type Values } from './texts'

export { tr, trIfKnown, word, said, shipped, formatNumber, formatDate, formatList, type TextKey } from './texts'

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
