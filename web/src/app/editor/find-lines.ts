// One job: where some lines of a difference stand, also after their file changed.

import type { DiffHunk } from '@/api/threads'
import { type NumberedLine, numberedLines } from '@/app/conversation'

export interface FoundLines {
  readonly hunk: number
  /** The first and the last of them, by their place in the hunk. */
  readonly from: number
  readonly to: number
  /** As they are numbered now. */
  readonly lines: readonly NumberedLine[]
  /** They stood on other numbers before. */
  readonly moved: boolean
}

const isOut = (line: NumberedLine) => line.op === 'remove'
const reads = (line: NumberedLine, as: NumberedLine) => line.text === as.text && isOut(line) === isOut(as)
/** A bracket or an empty line reads the same all over a file, and names no place in it. */
const tells = (line: NumberedLine) => /[\p{L}\p{N}]/u.test(line.text)

/** The first and last number that lines stand on in the file as it is now. `out`: all of them were taken out, and the
 * numbers are the ones they had. */
export function spanOf(lines: readonly NumberedLine[]): { out: boolean; from: number; to: number } {
  const standing = lines.filter(line => !isOut(line))
  const numbers = standing.length > 0 ? standing.map(line => line.next) : lines.map(line => line.old)
  return { out: standing.length === 0, from: numbers[0] ?? 0, to: numbers.at(-1) ?? 0 }
}

/** Where `lines` stand in `hunks` now: on their own numbers with the same text, or else at the one other place that
 * reads the same. `null` when there is no such place, or more than one to choose from. */
export function findLines(hunks: readonly DiffHunk[], lines: readonly NumberedLine[]): FoundLines | null {
  if (lines.length === 0) return null
  const places = hunks.flatMap((hunk, index) => {
    const rows = numberedLines(hunk)
    return rows.flatMap((_, from): Omit<FoundLines, 'moved'>[] => {
      const here = rows.slice(from, from + lines.length)
      return here.length === lines.length && here.every((line, at) => reads(line, lines[at]!))
        ? [{ hunk: index, from, to: from + lines.length - 1, lines: here }] : []
    })
  })
  const stayed = places.find(place => spanOf(place.lines).from === spanOf(lines).from)
  if (stayed !== undefined) return { ...stayed, moved: false }
  const [only, ...others] = places
  return only !== undefined && others.length === 0 && lines.some(tells) ? { ...only, moved: true } : null
}
