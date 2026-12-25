// One job: the notes a person wrote on lines of a work's files, held for this page and kept in this browser until its agent has them.

import { useCallback, useSyncExternalStore } from 'react'
import { type NumberedLine, spanOf } from '@/app/editor'
import { notePlace, notesKept, readWords, watchNotes, writeWords } from '../kept-words'

export interface LineNote {
  readonly id: string
  /** From the top of the repository, as Core names the work's files. */
  readonly path: string
  /** The lines as they read when it was written. */
  readonly lines: readonly NumberedLine[]
  /** The commit that was the work's result then; null when it had none. */
  readonly result: string | null
  readonly words: string
  /** Whether a reload would find it. */
  readonly kept: boolean
}

const held = new Map<string, readonly LineNote[]>()
const listeners = new Map<string, Set<() => void>>()

const isNumber = (value: unknown): value is number | null => value === null || typeof value === 'number'
const isLine = (value: unknown): value is NumberedLine => {
  const line = value as Partial<NumberedLine> | null
  return typeof line === 'object' && line !== null && typeof line.text === 'string' && isNumber(line.old) && isNumber(line.next)
    && (line.op === 'add' || line.op === 'remove' || line.op === 'context')
}

function readNote(workId: string, id: string): LineNote[] {
  const kept = readWords(notePlace(workId, id))
  const about = kept?.about as Partial<LineNote> | null | undefined
  if (kept === null || typeof about?.path !== 'string' || !Array.isArray(about.lines) || !about.lines.every(isLine)) return []
  return [{ id, path: about.path, lines: about.lines, result: about.result ?? null, words: kept.text, kept: true }]
}

/** What this browser keeps, with what it had no room to keep. */
const read = (workId: string) => [
  ...notesKept(workId).flatMap(id => readNote(workId, id)),
  ...(held.get(workId) ?? []).filter(note => !note.kept),
]

const byName = (a: string, b: string) => a < b ? -1 : a > b ? 1 : 0

/** In the order of the files and their lines, which is also the order they are sent in. Never two ways for the same
 * notes: a send that is tried again after a reload is the same command only with the same words. */
const inOrder = (notes: readonly LineNote[]) => notes.toSorted((a, b) => {
  const [one, other] = [spanOf(a.lines), spanOf(b.lines)]
  return byName(a.path, b.path) || one.from - other.from || one.to - other.to || byName(a.id, b.id)
})

function notesOf(workId: string): readonly LineNote[] {
  const notes = held.get(workId) ?? inOrder(read(workId))
  held.set(workId, notes)
  return notes
}

function put(workId: string, notes: readonly LineNote[]) {
  held.set(workId, inOrder(notes))
  listeners.get(workId)?.forEach(listener => listener())
}

function subscribe(workId: string, listener: () => void): () => void {
  const all = listeners.get(workId) ?? new Set()
  listeners.set(workId, all.add(listener))
  const unwatch = watchNotes(workId, () => put(workId, read(workId)))
  return () => {
    unwatch()
    all.delete(listener)
    // The next page reads them again. What the browser had no room for lives here alone.
    if (all.size === 0 && notesOf(workId).every(note => note.kept)) held.delete(workId)
  }
}

export function useLineNotes(workId: string): readonly LineNote[] {
  return useSyncExternalStore(
    useCallback(listener => subscribe(workId, listener), [workId]),
    useCallback(() => notesOf(workId), [workId]),
  )
}

/** Writes `words` as the note's; one with no words is no note. */
export function writeNote(workId: string, note: LineNote, words: string): void {
  const { id, path, lines, result } = note
  const written = writeWords(notePlace(workId, id), { text: words.trim() === '' ? '' : words, about: { path, lines, result } })
  const others = notesOf(workId).filter(other => other.id !== id)
  put(workId, written.text === '' ? others : [...others, { ...note, words: written.text, kept: written.kept }])
}

/** The agent has these notes. One that was changed since it was sent stays. */
export function dropNotes(workId: string, sent: readonly LineNote[]): void {
  for (const note of sent) if (notesOf(workId).some(({ id, words }) => id === note.id && words === note.words)) writeNote(workId, note, '')
}
