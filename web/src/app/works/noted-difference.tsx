// One job: what changed in one file of a work, with the person's notes beneath its lines.

import { useRef, useState } from 'react'
import type { FileDifference } from '@/api/code'
import type { Work } from '@/api/works'
import { FileDifferenceView, type NumberedLine } from '@/app/editor'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { CopyButton } from '../copy-button'
import { sameCommit } from './evidence'
import { LineNoteBox } from './line-note'
import { type LineNote, useLineNotes, writeNote } from './line-notes'
import { NotedLines } from './noted-lines'
import { notesMessages } from './notes-messages'
import { placeNote, type PlacedNote } from './placed-notes'
import { projectPath } from './project-path'

/** What the page knows of a work that its notes need. */
export interface Noting {
  /** The work can go back to its agent, and a note with it. */
  readonly offered: boolean
  /** The commit that is its result; null while it has none. */
  readonly result: string | null
}

const readSame = (a: readonly NumberedLine[], b: readonly NumberedLine[]) =>
  a.length === b.length && a.every((line, at) => line.text === b[at]!.text && line.old === b[at]!.old && line.next === b[at]!.next)

export function NotedDifference({ work, path, difference, noting: { offered, result } }: {
  work: Work
  path: string
  difference: FileDifference
  noting: Noting
}) {
  const t = useMessages(notesMessages)
  const home = useRef<HTMLDivElement>(null)
  const notes = useLineNotes(work.id).filter(note => note.path === path)
  const [writing, setWriting] = useState<LineNote | null>(null)
  /** One just begun has no words yet, and is nowhere but here. */
  const begun = offered && writing !== null && !notes.some(note => note.id === writing.id) ? [{ ...writing, words: '' }] : []
  const placed = [...notes, ...begun].map(note => placeNote(difference, note))

  const begin = (lines: readonly NumberedLine[]) => setWriting(
    placed.find(({ place }) => typeof place === 'object' && readSame(place.lines, lines))?.note
      ?? { id: crypto.randomUUID(), path, lines, result, words: '', kept: true })
  /** The keyboard goes back to the line the note is on. */
  const end = ({ place }: PlacedNote) => {
    setWriting(null)
    requestAnimationFrame(() => {
      const line = typeof place === 'object' ? home.current?.querySelector<HTMLElement>(`[data-line="${place.hunk}:${place.to}"]`) : null
      ;(line ?? home.current)?.focus()
    })
  }
  const remove = (placed: PlacedNote) => { writeNote(work.id, placed.note, ''); end(placed) }

  const lost = placed.filter(({ note, place }) => typeof place !== 'object' && note.words !== '')
  return (
    <div ref={home} tabIndex={-1} className="space-y-2 outline-none">
      {lost.length > 0 && <div className="max-w-2xl space-y-2 rounded-lg border border-warning/40 bg-warning/10 p-3 text-sm">
        <p>{t('goneHere')}</p>
        {lost.map(({ note, place }) => <div key={note.id} data-note={note.id} className="space-y-1.5">
          <NotedLines path={projectPath(work.prefix, note.path)} lines={note.lines} />
          <p dir="auto" className="break-words whitespace-pre-wrap">{note.words}</p>
          <div className="flex items-center gap-2">
            <Button type="button" size="sm" variant="ghost" onClick={() => remove({ note, place })}>{t('remove')}</Button>
            <CopyButton text={note.words} size="sm" label={t('copy')} />
          </div>
        </div>)}
      </div>}
      {difference.state !== 'unchanged' && <FileDifferenceView difference={difference} notes={{
        begin: offered ? begin : undefined,
        notes: placed.flatMap(({ note, place }) => typeof place !== 'object' ? [] : [{
          id: note.id, hunk: place.hunk, to: place.to,
          node: <LineNoteBox placed={{ note, place }} editing={offered && writing?.id === note.id}
            earlier={note.result !== null && result !== null && !sameCommit(note.result, result)}
            onWrite={(of, words) => writeNote(work.id, of, words)} onChange={offered ? () => setWriting(note) : undefined}
            onDone={() => end({ note, place })} onRemove={() => remove({ note, place })} />,
        }]),
      }} />}
    </div>
  )
}
