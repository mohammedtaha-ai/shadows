// One job: words written for a work's agent that it can no longer get, so that they are not lost.

import { type RefObject, useState } from 'react'
import type { Work } from '@/api/works'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { CopyButton } from '../copy-button'
import { sendingPlace, workPlace, writeWords } from '../kept-words'
import { actionMessages } from './action-messages'
import { dropNotes, useLineNotes } from './line-notes'
import { useWordsWithNotes } from './note-words'
import { NotedLines } from './noted-lines'
import { projectPath } from './project-path'
import { waitingWords } from './waiting-words'

export function UnsentWords({ work, home }: { work: Work; home: RefObject<HTMLElement | null> }) {
  const t = useMessages(actionMessages)
  const [words, setWords] = useState(() => waitingWords(work.id))
  const notes = useLineNotes(work.id)
  const withNotes = useWordsWithNotes(work.prefix)
  if (words === '' && notes.length === 0) return null
  const all = withNotes(words, notes.map(note => ({ ...note, gone: false })))
  return (
    <div className="max-w-2xl space-y-2 rounded-lg border border-border bg-card p-3 text-sm">
      <p className="text-muted-foreground">{t('unsent')}</p>
      {words !== '' && <p dir="auto" className="whitespace-pre-wrap break-words">{words}</p>}
      {notes.map(note => <div key={note.id} className="space-y-1.5">
        <NotedLines path={projectPath(work.prefix, note.path)} lines={note.lines} />
        <p dir="auto" className="whitespace-pre-wrap break-words">{note.words}</p>
      </div>)}
      <div className="flex flex-wrap gap-2">
        <CopyButton text={all} size="sm" label={t('copyUnsent')} />
        <Button type="button" size="sm" variant="ghost" onClick={() => {
          writeWords(workPlace(work.id), { text: '' })
          writeWords(sendingPlace(work.id), { text: '' })
          dropNotes(work.id, notes)
          setWords('')
          home.current?.focus()
        }}>{t('dropUnsent')}</Button>
      </div>
    </div>
  )
}
