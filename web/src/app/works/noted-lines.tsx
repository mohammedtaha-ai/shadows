// One job: the lines a note is on, for where their file is not in view.

import type { NumberedLine } from '@/app/editor'
import { placeName, signedLines } from './note-words'

/** Enough to know the place by. */
const SHOWN = 3

/** `path` as the project's folder names it. Code reads left to right in every language. */
export function NotedLines({ path, lines }: { path: string; lines: readonly NumberedLine[] }) {
  return (
    <div dir="ltr" className="min-w-0 space-y-1 text-start font-mono text-xs">
      <p className="break-all">{placeName(path, lines)}</p>
      <pre className="overflow-x-auto rounded-md bg-muted px-2 py-1 text-muted-foreground">
        {signedLines(lines).slice(0, SHOWN).join('\n')}{lines.length > SHOWN && '\n…'}
      </pre>
    </div>
  )
}
