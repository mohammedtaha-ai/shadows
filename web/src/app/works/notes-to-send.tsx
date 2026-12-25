// One job: the notes that go back with a work, listed where it is sent, and those that do not go unless the person says so.

import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { CopyButton } from '../copy-button'
import type { LineNote } from './line-notes'
import { NotedLines } from './noted-lines'
import { notesMessages } from './notes-messages'
import { linesOf, type PlacedNote } from './placed-notes'
import { projectPath } from './project-path'

export function NotesToSend({ notes, reading, prefix, anyway, busy, onAnyway, onRemove }: {
  notes: readonly PlacedNote[]
  /** Where their lines stand is still being read. */
  reading: boolean
  prefix: string
  /** Notes whose lines are gone that go all the same, by their ids. */
  anyway: ReadonlySet<string>
  busy: boolean
  onAnyway: (id: string, send: boolean) => void
  onRemove: (note: LineNote) => void
}) {
  const t = useMessages(notesMessages)
  if (notes.length === 0) return null
  return (
    <div className="space-y-2">
      <p className="text-sm font-medium">{t('yours')}</p>
      <ul className="max-h-96 space-y-2 overflow-y-auto">
        {notes.map(({ note, place }) => <li key={note.id} className="space-y-1.5 rounded-md border border-border/70 p-2 text-sm">
          <NotedLines path={projectPath(prefix, note.path)} lines={linesOf({ note, place })} />
          <p dir="auto" className="break-words whitespace-pre-wrap">{note.words}</p>
          {typeof place !== 'object' && !(reading && place === 'unread') && <>
            <p className="text-xs text-warning">{t(place === 'unread' ? 'unread' : 'gone')}</p>
            <label className="flex w-fit items-center gap-2 text-sm">
              <input type="checkbox" className="accent-primary" disabled={busy} checked={anyway.has(note.id)}
                onChange={event => onAnyway(note.id, event.target.checked)} />
              {t('sendAnyway')}
            </label>
          </>}
          <div className="flex items-center gap-2">
            <Button type="button" size="sm" variant="ghost" disabled={busy} onClick={() => onRemove(note)}>{t('remove')}</Button>
            <CopyButton text={note.words} size="sm" label={t('copy')} />
          </div>
        </li>)}
      </ul>
    </div>
  )
}
