// One job: the words a work goes back to its agent with, kept until the agent has them.

import { useQueryClient } from '@tanstack/react-query'
import { useEffect, useId, useRef, useState } from 'react'
import type { Attempt } from '@/api/command-id'
import { ApiError } from '@/api/error'
import { saveWorkAnswer, sendBackWork, type Work } from '@/api/works'
import { Button } from '@/components/ui/button'
import { fieldClass } from '@/components/ui/input'
import { useMessages } from '@/i18n'
import { joinWords, readWords, workPlace, writeWords } from '../kept-words'
import { actionMessages } from './action-messages'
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
  const client = useQueryClient()
  const place = workPlace(work.id)
  const [text, setText] = useState(() => joinWords(waitingWords(work.id), first))
  const [kept, setKept] = useState(true)
  // The command of a send whose answer never came outlives the page with its words.
  const pending = useRef<Attempt | null>(readWords(place)?.pending ?? null)
  const field = useRef<HTMLTextAreaElement>(null)
  const fieldId = useId()
  const noteId = useId()
  const write = (next: string) => {
    setText(next)
    setKept(writeWords(place, { text: next, pending: pending.current }).kept)
  }
  const send = useWorkCommand(
    ({ words }: { words: string }, commandId) => {
      pending.current = { fingerprint: words, commandId: pending.current?.fingerprint === words ? pending.current.commandId : commandId }
      setKept(writeWords(place, { text, pending: pending.current }).kept)
      return sendBackWork(work.id, pending.current.commandId, words)
    },
    async answer => {
      writeWords(place, { text: '' })
      await saveWorkAnswer(client, answer)
      onSent()
    },
    error => {
      if (error instanceof ApiError && error.problem.kind === 'daemon' && error.problem.code === 'COMMAND_CONFLICT') pending.current = null
    },
  )
  useEffect(() => { field.current?.focus() }, [])
  const words = text.trim()
  const press = () => { if (words !== '') send.press({ words }) }
  return (
    <div className="space-y-2 rounded-lg border border-border bg-card p-3">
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
      {!send.pending && <Refusal projectId={work.project_id} prefix={work.prefix} error={send.error} />}
      <div className="flex flex-wrap gap-2">
        <Button type="button" disabled={send.pending || words === ''} onClick={press}>{t(send.pending ? 'sending' : 'sendBackNow')}</Button>
        <Button type="button" variant="ghost" disabled={send.pending} onClick={onClose}>{t('cancel')}</Button>
      </div>
    </div>
  )
}
