// One job: a sent message's marks, read back from its words.
// The format is written in `describe.ts`: the two change together.
import type { PageMark } from '@/desktop'

const HEAD = /^I marked this page: (?:"([^"]*)", )?(\S+)\. The numbers are the ones drawn in (?:the picture|picture \d+); quoted words are the page's own\.$/
const NOTE = /^(\d+)\. (.*)$/
const FACTS = /^ {3}(a pencil drawing over |a rectangle over |words written on )?`([^`]*)`(?: · (?!component |named "|reads ")([^"·]+?))?(?: · named "([^"]*)")?(?: · reads "([^"]*)")?(?: · component (.+?))? · (?:no longer in the page|(?:\d+ × \d+ px )?at -?\d+, -?\d+)(?: · scrolled out of the picture)?$/

const KINDS: Record<string, PageMark['kind']> = { 'a pencil drawing over ': 'pencil', 'a rectangle over ': 'rectangle', 'words written on ': 'text' }
/** The names `picture.ts` gives a page's picture. */
const PICTURES = new Set(['page.png', 'page.jpg'])

export interface SentMark {
  readonly id: number
  readonly kind: PageMark['kind']
  /** Empty when the person wrote none. */
  readonly comment: string
  readonly selector: string; readonly role: string; readonly name: string; readonly words: string
  /** `SendButton in Card (src/send.tsx:12:5)`, or empty. */
  readonly component: string
  /** The whole line the agent reads. */
  readonly facts: string
}
export interface SentPage { readonly url: string; readonly title: string; readonly marks: readonly SentMark[] }

/** The person's own words and the pages under them; null when the message has no marks. */
export function readMarked(text: string): { words: string; pages: readonly SentPage[] } | null {
  const lines = text.split('\n')
  for (const [index, line] of lines.entries()) {
    if (!HEAD.test(line) || (index > 0 && lines[index - 1] !== '')) continue
    const pages = readPages(lines.slice(index))
    if (pages !== null) return { words: lines.slice(0, Math.max(0, index - 1)).join('\n'), pages }
  }
  return null
}

/** Every line as pages, one empty line between two, or null. */
function readPages(lines: readonly string[]): SentPage[] | null {
  const pages: SentPage[] = []
  let at = 0
  for (;;) {
    const head = HEAD.exec(lines[at] ?? '')
    if (head === null) return null
    const marks: SentMark[] = []
    for (at += 1; ; at += 2) {
      const note = NOTE.exec(lines[at] ?? '')
      const facts = FACTS.exec(lines[at + 1] ?? '')
      if (note === null || facts === null) break
      const [line, drawn = '', selector = '', role = '', name = '', words = '', component = ''] = facts
      marks.push({
        id: Number(note[1]), kind: KINDS[drawn] ?? 'element', comment: note[2] === '(no comment)' ? '' : note[2]!,
        selector, role, name, words, component, facts: line.slice(3),
      })
    }
    if (marks.length === 0) return null
    pages.push({ title: head[1] ?? '', url: head[2]!, marks })
    if (at === lines.length) return pages
    if (lines[at] !== '') return null
    at += 1
  }
}

/**
 * Which of a message's pictures are its pages'. They were added last, in the pages' order. When one
 * is missing, none is given to a page: which page a picture is of is never guessed.
 */
export function pagePictures<T extends { readonly name?: string | null }>(attachments: readonly T[], pages: number): { own: readonly T[]; ofPages: readonly T[] | null } {
  const from = attachments.length - pages
  const last = attachments.slice(Math.max(0, from))
  return from >= 0 && last.every(picture => PICTURES.has(picture.name ?? ''))
    ? { own: attachments.slice(0, from), ofPages: last }
    : { own: attachments, ofPages: null }
}
