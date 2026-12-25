// One job: one note beneath its lines, to read or to write.

import { useEffect, useId, useRef } from 'react'
import { Button } from '@/components/ui/button'
import { fieldClass } from '@/components/ui/input'
import { spanOf } from '@/app/editor'
import { useLocale, useMessages } from '@/i18n'
import { CopyButton } from '../copy-button'
import type { LineNote } from './line-notes'
import { notesMessages } from './notes-messages'
import { linesOf, type PlacedNote } from './placed-notes'

export function LineNoteBox({ placed: { note, place }, earlier, editing, onWrite, onChange, onDone, onRemove }: {
  placed: PlacedNote
  /** It was written on a result that is not the work's any more. */
  earlier: boolean
  editing: boolean
  onWrite: (note: LineNote, words: string) => void
  /** Left out where the work cannot go back to its agent: then a note can be read and copied. */
  onChange: (() => void) | undefined
  onDone: () => void
  onRemove: () => void
}) {
  const t = useMessages(notesMessages)
  const { direction } = useLocale()
  const id = useId()
  const field = useRef<HTMLTextAreaElement>(null)
  useEffect(() => { if (editing) field.current?.focus() }, [editing])
  const now = spanOf(linesOf({ note, place }))
  const before = spanOf(note.lines).from
  const title = t(now.out ? 'onOut' : now.from === now.to ? 'onLine' : 'onLines', { n: now.from, from: now.from, to: now.to })
  return (
    <div data-note={note.id} dir={direction} className="m-2 max-w-2xl space-y-2 rounded-lg border border-accent-line/40 bg-card p-3 text-start">
      {editing ? <label htmlFor={id} className="block text-xs font-medium">{title}</label> : <p className="text-xs text-muted-foreground">{title}</p>}
      {typeof place === 'object' && place.moved ? <p className="text-xs text-warning">{t('moved', { n: before })}</p>
        : earlier && <p className="text-xs text-warning">{t('earlier')}</p>}
      {editing ? <>
        <textarea ref={field} id={id} dir="auto" rows={2} value={note.words} aria-describedby={`${id}-later`}
          className={`${fieldClass} block resize-y pointer-coarse:text-base`} onChange={event => onWrite(note, event.target.value)}
          onKeyDown={event => {
            if (event.nativeEvent.isComposing) return
            if (event.key === 'Escape' || (event.key === 'Enter' && (event.ctrlKey || event.metaKey))) {
              event.preventDefault()
              event.stopPropagation()
              onDone()
            }
          }} />
        <p id={`${id}-later`} className="text-xs text-muted-foreground">{t('goesLater')}</p>
      </> : <p dir="auto" className="break-words whitespace-pre-wrap">{note.words}</p>}
      {!note.kept && <p role="status" className="text-xs text-warning">{t('notKept')}</p>}
      <div className="flex flex-wrap items-center gap-2">
        {editing && <Button type="button" size="sm" onClick={onDone}>{t('done')}</Button>}
        {!editing && onChange !== undefined && <Button type="button" size="sm" variant="outline" onClick={onChange}>{t('change')}</Button>}
        {note.words !== '' && <Button type="button" size="sm" variant="ghost" onClick={onRemove}>{t('remove')}</Button>}
        {!editing && <CopyButton text={note.words} size="sm" label={t('copy')} />}
      </div>
    </div>
  )
}
