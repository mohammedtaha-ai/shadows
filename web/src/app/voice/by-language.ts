// One job: cutting a text where its language changes, so each part gets a voice that speaks it.

export type SpokenLanguage = 'ar' | 'en'

export interface LanguagePart {
  readonly language: SpokenLanguage
  readonly text: string
}

/** At a space, or inside a word where its letters change script, as in «الـcommit». */
const CUTS = /(?<=\s)(?=\S)|(?<=[\p{Script=Arabic}\u0640])(?=\p{Script=Latin})|(?<=\p{Script=Latin})(?=\p{Script=Arabic})/u
const ARABIC = /\p{Script=Arabic}/u
/** One Latin letter alone, a list's «b» or a variable's `x`, is not worth another voice. */
const WORD = /\p{L}.*\p{L}/u

/** Numbers and signs go with the words before them, or at the start with those after. A text
 * with no words at all is read as English. */
export function byLanguage(text: string): LanguagePart[] {
  const parts: { language: SpokenLanguage | null; text: string }[] = []
  for (const piece of text.split(CUTS)) {
    const language = ARABIC.test(piece) ? 'ar' : WORD.test(piece) ? 'en' : null
    const last = parts.at(-1)
    if (last !== undefined && (language === null || last.language === null || last.language === language)) {
      last.text += piece
      last.language ??= language
    } else parts.push({ language, text: piece })
  }
  return parts.map(part => ({ language: part.language ?? 'en', text: part.text.trim() })).filter(part => part.text !== '')
}
