// One job: where the lines of each note stand in a work's files as they are now.

import { useQueries } from '@tanstack/react-query'
import type { FileDifference } from '@/api/code'
import { workDifferenceQuery } from '@/api/works'
import { findLines, type FoundLines, type NumberedLine } from '@/app/editor'
import { type LineNote, useLineNotes } from './line-notes'

export interface PlacedNote {
  readonly note: LineNote
  /** `gone`: its lines are not in what the work changed any more. `unread`: whether they are could not be read. */
  readonly place: FoundLines | 'gone' | 'unread'
}

/** Its lines as they stand now, or as they were when it was written if they stand nowhere. */
export const linesOf = ({ note, place }: PlacedNote): readonly NumberedLine[] => typeof place === 'object' ? place.lines : note.lines

export function placeNote(difference: FileDifference, note: LineNote): PlacedNote {
  if (difference.state === 'unread' || difference.state === 'unreadable') return { note, place: 'unread' }
  return { note, place: (difference.state === 'changed' ? findLines(difference.hunks, note.lines) : null) ?? 'gone' }
}

/** Every note of a work. `reading` while any file with a note is being read: what is said of it may be from before. */
export function usePlacedNotes(workId: string): { notes: readonly PlacedNote[]; reading: boolean } {
  const notes = useLineNotes(workId)
  const paths = [...new Set(notes.map(note => note.path))]
  const reads = useQueries({ queries: paths.map(path => workDifferenceQuery(workId, path)) })
  return {
    notes: notes.map(note => {
      const difference = reads[paths.indexOf(note.path)]?.data
      return difference === undefined ? { note, place: 'unread' } : placeNote(difference, note)
    }),
    reading: reads.some(read => read.isFetching),
  }
}
