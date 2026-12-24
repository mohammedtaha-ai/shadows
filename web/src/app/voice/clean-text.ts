// One job: a reply's markdown as words worth hearing, cut into sentences.

/** What quotes and list items put before their own content. */
const CONTAINERS = /^(?:[ \t]*(?:>|(?:[-*+]|\d{1,9}[.)])(?=[ \t])))*[ \t]*/
const RUN = /^([ \t]*)(`{3,}|~{3,})(.*)$/s
/** A stream joins a turn's messages with nothing between them, so a message that begins with a
 * fence can leave it in the middle of a line, after the end of the message before it. */
const JOINED_RUN = /^((?:(?!```).)*?)((?<=[.!?:؟…])~{3,}|`{3,})[^\s`~]*\s*$/su
/** For the same reason words can follow a closing fence at once: a sentence, not a language's name. */
const JOINED_WORDS = /^[^\s`~](?:.*\s\S|.*[.!?:؟…]\s*$)/su

interface Fence {
  readonly mark: string
  /** Where its mark stands, past any quote signs: a closing one stands no more than three further. */
  readonly column: number
  /** How many quotes it stands in; it ends with them. */
  readonly quotes: number
}

/** `markdown` with every fenced block blanked where it stands. The length and the lines stay, and
 * what a finished line turned out to be never changes as more text arrives, so a place in the
 * text can be kept while it streams. A fence not closed yet runs to the end. */
export function withoutCode(markdown: string): string {
  let fence: Fence | null = null
  const lines: string[] = []
  for (const line of markdown.split('\n')) {
    const words = fence === null ? line : afterFence(line, fence)
    if (words === null) {
      lines.push(blank(line))
      continue
    }
    const opened = opening(words)
    fence = opened?.fence ?? null
    const heard = opened === null ? words : words.slice(0, opened.at)
    const from = line.length - words.length
    lines.push(' '.repeat(from) + heard + blank(line.slice(from + heard.length)))
  }
  return lines.join('\n')
}

const blank = (text: string) => ' '.repeat(text.length)
const width = (space: string) => space.replaceAll('\t', '    ').length

/** The fence `line` opens, and from where on the line is code. */
function opening(line: string): { fence: Fence; at: number } | null {
  const container = CONTAINERS.exec(line)![0]
  const quotes = container.split('>').length - 1
  const run = RUN.exec(line.slice(container.length))
  // Backticks after the mark make it inline code.
  if (run !== null && !(run[2]!.startsWith('`') && run[3]!.includes('`'))) {
    const within = container.slice(container.lastIndexOf('>') + 1)
    return { fence: { mark: run[2]!, column: width(quotes > 0 ? within.replace(/^ /, '') : within), quotes }, at: 0 }
  }
  const joined = JOINED_RUN.exec(line)
  return joined === null ? null : { fence: { mark: joined[2]!, column: 0, quotes }, at: joined[1]!.length }
}

/** What on `line` is no longer in `fence`, or `null` when all of it is. */
function afterFence(line: string, fence: Fence): string | null {
  let inside = line
  for (let quote = 0; quote < fence.quotes; quote += 1) {
    const sign = /^[ \t]*> ?/.exec(inside)
    if (sign === null) return line
    inside = inside.slice(sign[0].length)
  }
  const run = RUN.exec(inside)
  if (run === null || !run[2]!.startsWith(fence.mark) || width(run[1]!) > fence.column + 3) return null
  const rest = run[3]!
  return rest.trim() === '' ? '' : JOINED_WORDS.test(rest) ? rest : null
}

/** Code, tables and markup are left out; a link is read as its words. */
export function spoken(markdown: string): string {
  return withoutCode(markdown)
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
