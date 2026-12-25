// One job: one note an agent kept: reading it, correcting it, and forgetting it.

import { useMutation, useQueryClient } from '@tanstack/react-query'
import { type RefObject, useEffect, useId, useRef, useState } from 'react'
import { agentMemoryQuery, correctNote, forgetNote, type MemoryNote } from '@/api/agent-reading'
import { type Attempt, attemptFor } from '@/api/command-id'
import { Button } from '@/components/ui/button'
import { Ltr, useMessages } from '@/i18n'
import { ConfirmPanel } from '../confirm-panel'
import { ErrorLine } from '../error-line'
import { useMoment } from '../moment'
import { TextArea } from './form-field'
import { agentsMessages } from './messages'
import { readingMessages } from './reading-messages'

/** What the person is writing, the text it is written over, and the text it began from. */
interface Draft { text: string; base: string; from: string }

const focusSelf = (element: HTMLElement | null) => element?.focus()
const focusFirstButton = (element: HTMLElement | null) => element?.querySelector('button')?.focus()

/** Once `open` ends, the keyboard goes on from the button that opened it. */
function useFocusAfter(open: boolean, back: RefObject<HTMLButtonElement | null>) {
  const was = useRef(false)
  useEffect(() => {
    if (was.current && !open) back.current?.focus()
    was.current = open
  }, [open, back])
}

export function NoteRow({ slug, note, onEditing, onForgotten }: {
  slug: string
  note: MemoryNote
  /** `written`: the text differs from what it began from. */
  onEditing: (editing: boolean, written: boolean) => void
  onForgotten: () => void
}) {
  const t = useMessages(readingMessages)
  const moment = useMoment()
  const body = useId()
  const [open, setOpen] = useState(false)
  const [draft, setDraft] = useState<Draft | null>(null)
  const [saved, setSaved] = useState(false)
  const [forgetting, setForgetting] = useState(false)
  const name = note.path.split('/').at(-1) ?? note.path
  const about = note.state === 'text' ? /^---\r?\n[^]*?^description:\s*(.+)$/m.exec(note.text)?.[1] : undefined
  const edit = (next: Draft | null) => { setDraft(next); onEditing(next !== null, next !== null && next.text !== next.from) }
  const reading = useRef<HTMLButtonElement>(null)
  const forget = useRef<HTMLButtonElement>(null)
  useFocusAfter(draft !== null, reading)
  useFocusAfter(forgetting, forget)

  return (
    <li className="space-y-2 px-3 py-2">
      <div className="flex flex-wrap items-start gap-2">
        <div className="min-w-0 flex-1 basis-48 space-y-0.5">
          {note.index && <p className="text-xs font-medium">{t('noteIndex')}</p>}
          {about !== undefined && <p dir="auto" className="text-sm break-words">{about}</p>}
          <p className="text-xs [overflow-wrap:anywhere]"><Ltr><code>{note.path}</code></Ltr></p>
          <p className="text-xs text-muted-foreground">{t('noteWhen', { date: moment(note.modified_at) })}</p>
        </div>
        <div className="flex shrink-0 gap-1">
          <Button ref={reading} type="button" size="sm" variant="ghost" aria-expanded={open} aria-controls={body} disabled={draft !== null}
            aria-label={t(open ? 'noteCloseNamed' : 'noteReadNamed', { name })} onClick={() => { setOpen(!open); setSaved(false) }}>
            {open ? t('noteClose') : t('noteRead')}
          </Button>
          <Button ref={forget} type="button" size="sm" variant="ghost" disabled={draft !== null || forgetting}
            aria-label={t('noteForgetNamed', { name })} onClick={() => setForgetting(true)}>{t('noteForget')}</Button>
        </div>
      </div>
      {open && <div id={body} className="space-y-2">
        {note.state !== 'text' && draft === null
          ? <p className="text-xs text-muted-foreground">{t(note.state === 'too_large' ? 'noteTooLarge' : 'noteNotText')}</p>
          : draft === null
            ? <>
              <pre tabIndex={0} dir="auto" aria-label={t('noteText', { name })}
                className="max-h-72 overflow-auto rounded bg-background px-2 py-1.5 text-start font-sans text-xs whitespace-pre-wrap [overflow-wrap:anywhere]">
                {note.state === 'text' && note.text}
              </pre>
              <Button type="button" size="sm" variant="outline" onClick={() => {
                if (note.state === 'text') edit({ text: note.text, base: note.hash, from: note.text })
                setSaved(false)
              }}>{t('noteCorrect')}</Button>
              {saved && <p role="status" className="text-xs text-muted-foreground">
                {t('noteSaved')} {!note.index && t('noteIndexMayRepeat')}
              </p>}
            </>
            : <Correction slug={slug} path={note.path} name={name} draft={draft} onChange={edit}
              onSaved={() => { edit(null); setSaved(true) }} />}
      </div>}
      {forgetting && <Forgetting slug={slug} note={note} name={name}
        onClose={() => setForgetting(false)} onForgotten={onForgotten} />}
    </li>
  )
}

function Correction({ slug, path, name, draft, onChange, onSaved }: {
  slug: string
  path: string
  name: string
  draft: Draft
  onChange: (draft: Draft | null) => void
  onSaved: () => void
}) {
  const t = useMessages(readingMessages)
  const form = useMessages(agentsMessages)
  const client = useQueryClient()
  const attempt = useRef<Attempt | null>(null)
  const save = useMutation({
    retry: false,
    mutationFn: ({ text, base }: Draft) => {
      const note = { path, base, text }
      attempt.current = attemptFor(attempt.current, note)
      return correctNote(slug, note, attempt.current.commandId)
    },
    onSuccess: async result => {
      attempt.current = null
      await client.invalidateQueries({ queryKey: agentMemoryQuery(slug).queryKey })
      if (result.outcome === 'corrected') onSaved()
    },
  })
  const refused = save.data?.outcome === 'changed' ? save.data : null
  const there = refused?.current
  return (
    <form className="space-y-2" onSubmit={event => {
      event.preventDefault()
      if (!save.isPending) save.mutate(draft)
    }}>
      <TextArea ref={focusSelf} aria-label={t('noteText', { name })} dir="auto" rows={8} value={draft.text} disabled={save.isPending}
        onChange={event => onChange({ ...draft, text: event.target.value })} />
      {save.error !== null && <ErrorLine error={save.error} />}
      {save.data?.outcome === 'not_done' && <NotDone message={save.data.message} />}
      {refused !== null && (there == null
        ? <p role="alert" className="text-xs text-warning">{t('noteGone')}</p>
        : <div ref={focusSelf} tabIndex={-1} role="alert" className="space-y-2 rounded-md border border-border p-2 text-xs">
          <p className="text-warning">{t('noteChanged')}</p>
          {there.state === 'text'
            ? <pre dir="auto" className="max-h-48 overflow-auto text-start font-sans whitespace-pre-wrap [overflow-wrap:anywhere]">{there.text}</pre>
            : <p>{t(there.state === 'too_large' ? 'noteTooLarge' : 'noteNotText')}</p>}
          <div className="flex flex-wrap gap-2">
            <Button type="button" size="sm" variant="outline" onClick={() => onChange(null)}>{t('noteTakeTheirs')}</Button>
            {there.state === 'text' && <Button type="button" size="sm" variant="outline" disabled={save.isPending}
              onClick={() => {
                const over = { ...draft, base: there.hash }
                onChange(over)
                save.mutate(over)
              }}>{t('noteKeepMine')}</Button>}
          </div>
        </div>)}
      <div className="flex gap-2">
        <Button type="submit" size="sm" disabled={save.isPending || refused !== null}>
          {save.isPending ? t('noteSaving') : t('noteSave')}
        </Button>
        <Button type="button" size="sm" variant="outline" disabled={save.isPending} onClick={() => onChange(null)}>{t('noteCancel')}</Button>
      </div>
      {draft.text !== draft.from && !save.isPending && <p role="status" className="text-xs font-medium text-warning">{form('unsavedOrCancel')}</p>}
    </form>
  )
}

function Forgetting({ slug, note, name, onClose, onForgotten }: {
  slug: string
  note: MemoryNote
  name: string
  onClose: () => void
  onForgotten: () => void
}) {
  const t = useMessages(readingMessages)
  const client = useQueryClient()
  const attempt = useRef<Attempt | null>(null)
  // The text the question was asked over: a note that changes under the question is not forgotten unread.
  const [base] = useState(note.state === 'text' ? note.hash : null)
  const forget = useMutation({
    retry: false,
    mutationFn: () => {
      const asked = { path: note.path, base }
      attempt.current = attemptFor(attempt.current, { forget: asked })
      return forgetNote(slug, asked, attempt.current.commandId)
    },
    onSuccess: async result => {
      attempt.current = null
      if (result.outcome === 'forgotten') onForgotten()
      await client.invalidateQueries({ queryKey: agentMemoryQuery(slug).queryKey })
      if (result.outcome === 'forgotten') onClose()
    },
  })
  const question = t('forgetQuestion', { name })
  if (forget.data?.outcome === 'changed') return <div key="changed" ref={focusFirstButton} className="space-y-2">
    <p role="alert" className="text-xs text-warning">{t('forgetChanged')}</p>
    <Button type="button" size="sm" variant="outline" onClick={onClose}>{t('noteClose')}</Button>
  </div>
  return <div key="ask" ref={focusFirstButton} className="space-y-2">
    <ConfirmPanel
      question={question} description={<>{t(note.index ? 'forgetIndex' : 'forgetNote')} {t('forgetCannot')}</>}
      error={forget.error} confirmLabel={t('noteForget')} pending={forget.isPending} pendingLabel={t('noteForgetting')}
      cancelLabel={t('noteCancel')} cancelDisabledWhilePending onCancel={onClose} onConfirm={() => forget.mutate()}
      presentation={{ kind: 'inline', ariaLabel: question, className: 'grid gap-3 rounded-md border border-destructive-border p-3', heading: true }}
    />
    {forget.data?.outcome === 'not_done' && <NotDone message={forget.data.message} />}
  </div>
}

function NotDone({ message }: { message: string }) {
  const t = useMessages(readingMessages)
  return <p role="alert" className="text-xs text-destructive-foreground">{t('noteNotDone')} <Ltr>{message}</Ltr></p>
}
