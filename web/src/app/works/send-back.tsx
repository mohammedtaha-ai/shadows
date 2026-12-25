// One job: the words a work goes back to its agent with, kept until the agent has them.

import { useQueryClient } from '@tanstack/react-query'
import { useEffect, useId, useRef, useState } from 'react'
import type { Attempt } from '@/api/command-id'
import { ApiError } from '@/api/error'
import { fitsSendBack, saveWorkAnswer, sendBackWork, type Work } from '@/api/works'
import { Button } from '@/components/ui/button'
import { fieldClass } from '@/components/ui/input'
import { useMessages } from '@/i18n'
import { joinWords, readWords, sendingPlace, workPlace, writeWords } from '../kept-words'
import { actionMessages } from './action-messages'
import { dropNotes, type LineNote, writeNote } from './line-notes'
import { useWordsWithNotes } from './note-words'
import { notesMessages } from './notes-messages'
import { NotesToSend } from './notes-to-send'
import { linesOf, usePlacedNotes } from './placed-notes'
import { Refusal } from './refusal'
import { useWorkCommand } from './use-work-command'
import { waitingWords } from './waiting-words'

export function SendBack({ work, first, onSent, onClose }: {
  work: Work
  /** What the field starts with, after any words of the person's that wait in it. */
  first: string
  onSent: () => void
  onClose: () => void
}) {
  const t = useMessages(actionMessages)
  const tNotes = useMessages(notesMessages)
  const client = useQueryClient()
  const place = workPlace(work.id)
  const [text, setText] = useState(() => joinWords(waitingWords(work.id), first))
  const [kept, setKept] = useState(true)
  // The command of a send whose answer never came outlives the page, also when notes alone were sent.
  const sending = sendingPlace(work.id)
  const pending = useRef<Attempt | null>(readWords(sending)?.pending ?? null)
  const field = useRef<HTMLTextAreaElement>(null)
  const fieldId = useId()
  const noteId = useId()
  const { notes, reading } = usePlacedNotes(work.id)
  const withNotes = useWordsWithNotes(work.prefix)
  const [anyway, setAnyway] = useState<ReadonlySet<string>>(new Set())
  const going = notes.filter(({ note, place: at }) => typeof at === 'object' || anyway.has(note.id))
  const words = withNotes(text, going.map(placed => ({ ...placed.note, lines: linesOf(placed), gone: typeof placed.place !== 'object' })))
  const fits = fitsSendBack(words)
  const write = (next: string) => {
    setText(next)
    setKept(writeWords(place, { text: next }).kept)
  }
  const send = useWorkCommand(
    ({ words: said }: { words: string; notes: readonly LineNote[] }, commandId) => {
      const command = { fingerprint: said, commandId: pending.current?.fingerprint === said ? pending.current.commandId : commandId }
      pending.current = command
      writeWords(sending, { text: command.commandId, pending: command })
      return sendBackWork(work.id, command.commandId, said)
    },
    async (answer, sent) => {
      writeWords(place, { text: '' })
      writeWords(sending, { text: '' })
      dropNotes(work.id, sent.notes)
      await saveWorkAnswer(client, answer)
      onSent()
    },
    error => {
      if (error instanceof ApiError && error.problem.kind === 'daemon' && error.problem.code === 'COMMAND_CONFLICT') pending.current = null
    },
  )
  useEffect(() => { field.current?.focus() }, [])
  // Where the lines of the notes stand must be known first: one whose lines are gone does not go unseen.
  const ready = words !== '' && fits && !reading
  const press = () => { if (ready) send.press({ words, notes: going.map(({ note }) => note) }) }
  return (
    <div data-send-back className="space-y-2 rounded-lg border border-border bg-card p-3">
      <NotesToSend notes={notes} reading={reading} prefix={work.prefix} anyway={anyway} busy={send.pending}
        onAnyway={(id, go) => setAnyway(before => new Set(go ? [...before, id] : [...before].filter(other => other !== id)))}
        onRemove={note => { writeNote(work.id, note, ''); field.current?.focus() }} />
      <label htmlFor={fieldId} className="block text-sm font-medium">{t('sendBackLabel')}</label>
      <textarea ref={field} id={fieldId} dir="auto" rows={3} value={text} readOnly={send.pending} placeholder={t('sendBackHint')}
        aria-describedby={noteId} onChange={event => write(event.target.value)} className={`${fieldClass} block resize-y`}
        onKeyDown={event => {
          if (event.nativeEvent.isComposing) return
          if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) { event.preventDefault(); press() }
          else if (event.key === 'Escape' && !send.pending) { event.preventDefault(); onClose() }
        }} />
      <p id={noteId} className="text-xs text-muted-foreground">{t('sendBackNote')}</p>
      {!kept && text !== '' && <p role="status" className="text-xs text-warning">{t('wordsNotKept')}</p>}
      {!fits && <p role="status" className="text-sm text-warning">{tNotes('tooLong')}</p>}
      {reading && !send.pending && <p role="status" className="text-xs text-muted-foreground">{tNotes('reading')}</p>}
      {!send.pending && <Refusal projectId={work.project_id} prefix={work.prefix} error={send.error} />}
      <div className="flex flex-wrap gap-2">
        <Button type="button" disabled={send.pending || !ready} onClick={press}>{t(send.pending ? 'sending' : 'sendBackNow')}</Button>
        <Button type="button" variant="ghost" disabled={send.pending} onClick={onClose}>{t('cancel')}</Button>
      </div>
    </div>
  )
}
