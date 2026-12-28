// What a quote is once it is part of a message: Markdown an agent reads by itself.

export interface Quote {
  readonly id: string
  /** The selected words, as they were written. */
  readonly text: string
  /** The person's answer to them; may be empty. */
  readonly reply: string
  /** Who said them, for the reply field. */
  readonly who: string
}

/** Each quote as a `>` block with its reply on the next line, then the person's own words. */
export function withQuotes(quotes: readonly Pick<Quote, 'text' | 'reply'>[], words: string): string {
  const blocks = quotes.map(quote => {
    const quoted = quote.text.split('\n').map(line => (line.trim() === '' ? '>' : `> ${line}`)).join('\n')
    // A blank line would part the reply's end from its quote.
    const reply = quote.reply.trim().replace(/\n\s*\n/g, '\n')
    return reply === '' ? quoted : `${quoted}\n${reply}`
  })
  // A `/command` must still be the message's first word.
  return (words.startsWith('/') ? [words, ...blocks] : [...blocks, words]).filter(part => part !== '').join('\n\n')
}

/** A message's words split into its `>` blocks and the rest. */
export function quoteParts(text: string): { quoted: boolean; text: string }[] {
  const parts: { quoted: boolean; lines: string[] }[] = []
  for (const line of text.split('\n')) {
    const quoted = line === '>' || line.startsWith('> ')
    const last = parts.at(-1)
    const shown = quoted ? line.slice(2) : line
    if (last !== undefined && last.quoted === quoted) last.lines.push(shown)
    else parts.push({ quoted, lines: [shown] })
  }
  return parts
    .map(part => ({ quoted: part.quoted, text: part.lines.join('\n').replace(/^\n+|\n+$/g, '') }))
    .filter(part => part.text !== '')
}
