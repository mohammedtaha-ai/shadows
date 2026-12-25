// One job: the one text a work goes back to its agent with: what the person asks for, then each note under its lines.

import { type NumberedLine, spanOf } from '@/app/editor'
import { useMessages } from '@/i18n'
import { type NoteMessage, notesMessages } from './notes-messages'
import { projectPath } from './project-path'

const MARKS = { add: '+ ', remove: '- ', context: '  ' } as const
/** The lines are there to be found by, and the agent has the file: more of them would only cost. */
const MOST_LINES = 12
const LONGEST_LINE = 300

export interface SaidNote {
  /** From the top of the repository. */
  readonly path: string
  readonly lines: readonly NumberedLine[]
  readonly words: string
  /** The lines stand nowhere any more. */
  readonly gone: boolean
}

/** `file:line`, which people and agents both read as a place. */
export function placeName(path: string, lines: readonly NumberedLine[]): string {
  const { from, to } = spanOf(lines)
  return from === to ? `${path}:${from}` : `${path}:${from}-${to}`
}

const short = (text: string) => text.length <= LONGEST_LINE ? text : `${text.slice(0, LONGEST_LINE).replace(/[\uD800-\uDBFF]$/, '')}…`

/** The text of the lines. Where one was taken out among them, each says whether it was, came in, or stayed. */
export function signedLines(lines: readonly NumberedLine[]): string[] {
  const signed = lines.some(line => line.op === 'remove')
  return lines.map(({ op, text }) => `${signed ? MARKS[op] : ''}${text}`)
}

function quote(lines: readonly NumberedLine[]): string[] {
  const all = signedLines(lines).map(line => `> ${short(line)}`)
  return all.length <= MOST_LINES ? all : [...all.slice(0, MOST_LINES / 2), '> …', ...all.slice(-MOST_LINES / 2)]
}

function noteWords({ path, lines, words, gone }: SaidNote, prefix: string, t: (key: NoteMessage) => string): string {
  const about = [...spanOf(lines).out ? [t('sentOut')] : [], ...gone ? [t('sentGone')] : []]
  const name = [placeName(projectPath(prefix, path), lines), ...about.map(said => `(${said})`)].join(' ')
  return [name, ...quote(lines), words.trim()].join('\n')
}

/** `prefix` is where the project's folder lies in the repository: its agent works in that folder. */
export function useWordsWithNotes(prefix: string): (words: string, notes: readonly SaidNote[]) => string {
  const t = useMessages(notesMessages)
  return (words, notes) => [words.trim(), ...notes.map(note => noteWords(note, prefix, t))].filter(part => part !== '').join('\n\n')
}
