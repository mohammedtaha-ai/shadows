// One job: a reply's markdown as words worth hearing, cut into sentences.

/** Code, tables and markup are left out; a link is read as its words. */
export function spoken(markdown: string): string {
  return markdown
    .replace(/(```|~~~)[\s\S]*?(\1|$)/g, ' ')
    .replace(/<[^>]+>/g, ' ')
    .replace(/!\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
    .replace(/\bhttps?:\/\/\S+?(?=[.,;:!?،؟]?(\s|$))/g, 'link')
    .replace(/^\s*\|.*\|\s*$/gm, ' ')
    .replace(/^\s{0,3}(#{1,6}\s+|>\s?|[-*+]\s+|\d+[.)]\s+)/gm, '')
    .replace(/^\s*([-*_]\s*){3,}$/gm, ' ')
    .replace(/(\*\*|__|~~|`|\*)/g, '')
    .replace(/[ \t]+/g, ' ')
    .replace(/\n\s*\n+/g, '\n')
    .trim()
}

// A full stop followed by a space, so "3.5" and "app.rs" stay whole.
const END = /[.!?؟…](?=\s)|\n/g

/** The finished sentences of `text` from `from` on, and where the next one starts.
 * `final` takes the unfinished rest too. */
export function sentences(text: string, from: number, final: boolean): { parts: string[]; next: number } {
  const parts: string[] = []
  let next = from
  END.lastIndex = from
  for (let match = END.exec(text); match !== null; match = END.exec(text)) {
    const end = match.index + 1
    const part = text.slice(next, end).trim()
    if (part !== '') parts.push(part)
    next = end
  }
  if (final) {
    const rest = text.slice(next).trim()
    if (rest !== '') parts.push(rest)
    next = text.length
  }
  return { parts, next }
}

/** `sentence` in pieces of at most `max` characters, cut at spaces where it can. */
export function within(sentence: string, max: number): string[] {
  const pieces: string[] = []
  let rest = sentence
  while (rest.length > max) {
    const space = rest.lastIndexOf(' ', max)
    const cut = space > max / 2 ? space : max
    pieces.push(rest.slice(0, cut).trim())
    rest = rest.slice(cut).trim()
  }
  if (rest !== '') pieces.push(rest)
  return pieces
}
