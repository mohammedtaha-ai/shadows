// One job: which texts hold the words a person typed, however either was written.

/** Text as it is searched: Arabic is typed without its vowel marks, and its hamzas and endings vary by hand. */
function folded(text: string): string {
  return text.toLowerCase().replace(/[\u064B-\u0652\u0670\u0640]/g, '').replace(/[أإآٱ]/g, 'ا').replace(/ى/g, 'ي').replace(/ة/g, 'ه')
}

export function wordsOf(typed: string): string[] {
  return folded(typed).split(/\s+/).filter(Boolean)
}

/** 0 when a word is missing, so nothing far-fetched is offered; 1 when the text begins with the first of them. */
export function fit(words: readonly string[], text: string): 0 | 0.5 | 1 {
  const all = folded(text)
  if (!words.every(word => all.includes(word))) return 0
  return all.startsWith(words[0] ?? '') ? 1 : 0.5
}

/** The items that hold every word, at most `most`: first those whose name begins with them, then those
 * whose name holds them, then those that say them elsewhere; as they came within each. */
export function fitting<T>(items: readonly T[], words: readonly string[], most: number,
  name: (item: T) => string, elsewhere: (item: T) => string): { items: T[]; more: boolean } {
  const ranked: [T[], T[], T[]] = [[], [], []]
  for (const item of items) {
    const named = fit(words, name(item))
    if (named === 1) ranked[0].push(item)
    else if (named > 0) ranked[1].push(item)
    else if (fit(words, `${name(item)} ${elsewhere(item)}`) > 0) ranked[2].push(item)
  }
  const all = ranked.flat()
  return { items: all.slice(0, most), more: all.length > most }
}
