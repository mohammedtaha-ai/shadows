// One job: what an agent remembers: what Shadows tells it at each opening, and the notes in its folder.

import { useQuery } from '@tanstack/react-query'
import { type ReactNode, useEffect, useRef, useState } from 'react'
import { agentMemoryQuery, assistantToldQuery, type AgentMemory as Memory, type MemoryNote } from '@/api/agent-reading'
import { useOpenSettings } from '@/app/navigation'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { Ltr, useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { NoteRow } from './note-row'
import { readingMessages } from './reading-messages'

/** A note being corrected, and whether the person changed its text yet. */
interface Correcting { note: MemoryNote; written: boolean }

export function AgentMemory({ slug, onUnsavedChange }: { slug: string; onUnsavedChange?: (unsaved: boolean) => void }) {
  const t = useMessages(readingMessages)
  const [correcting, setCorrecting] = useState<Correcting[]>([])
  const unsaved = correcting.some(({ written }) => written)
  useEffect(() => {
    onUnsavedChange?.(unsaved)
    return () => onUnsavedChange?.(false)
  }, [unsaved, onUnsavedChange])
  return (
    <section aria-label={t('memoryTitle')} className="space-y-4">
      <div className="space-y-1">
        <h2 className="text-sm font-medium">{t('memoryTitle')}</h2>
        <p className="text-xs text-muted-foreground">{t('memoryHint')}</p>
      </div>
      <Told slug={slug} unsaved={unsaved} />
      <Notes slug={slug} correcting={correcting} onCorrecting={setCorrecting} />
    </section>
  )
}

function Told({ slug, unsaved }: { slug: string; unsaved: boolean }) {
  const t = useMessages(readingMessages)
  const told = useQuery(assistantToldQuery(slug))
  const openSettings = useOpenSettings()
  return (
    <div className="space-y-2">
      <h3 className="text-sm text-muted-foreground">{t('toldTitle')}</h3>
      {told.error !== null ? <ErrorLine error={told.error} onRetry={() => void told.refetch()} />
        : told.data === undefined ? <SkeletonContent label={t('toldLoading')} />
          : <>
            <Words title={t('toldInstructions')} text={told.data.instructions} none={t('toldUnread')}>
              {t('toldInstructionsWhere')}
            </Words>
            <Words title={t('toldAdded')} text={told.data.added} none={t('toldNothing')}>
              {t('toldAddedWhere')}{' '}
              <Button type="button" variant="link" size="sm" className="h-auto p-0" disabled={unsaved} onClick={() => openSettings('account')}>
                {t('toldOpenAccount')}
              </Button>
            </Words>
          </>}
    </div>
  )
}

function Words({ title, text, none, children }: { title: string; text: string | null; none: string; children: ReactNode }) {
  return (
    <details className="rounded-md border border-border px-3 py-2 text-sm">
      <summary className="cursor-pointer">{title}</summary>
      <div className="mt-2 space-y-2">
        {text === null ? <p className="text-xs text-muted-foreground">{none}</p>
          : <pre tabIndex={0} dir="auto" aria-label={title}
            className="max-h-72 overflow-auto rounded bg-background px-2 py-1.5 text-start font-sans text-xs whitespace-pre-wrap [overflow-wrap:anywhere]">{text}</pre>}
        <p className="text-xs text-muted-foreground">{children}</p>
      </div>
    </details>
  )
}

function Notes({ slug, correcting, onCorrecting }: {
  slug: string
  correcting: Correcting[]
  onCorrecting: (change: (now: Correcting[]) => Correcting[]) => void
}) {
  const t = useMessages(readingMessages)
  const memory = useQuery(agentMemoryQuery(slug))
  const heading = useRef<HTMLHeadingElement>(null)
  // A note being corrected stays on the page when it leaves the folder: the person's text is in it.
  const notes = memory.data?.notes ?? []
  const rows = [...notes, ...correcting.map(({ note }) => note).filter(note => !notes.some(there => there.path === note.path))]
  return (
    <div className="space-y-2">
      <h3 ref={heading} tabIndex={-1} className="text-sm text-muted-foreground outline-none">{t('notesTitle')}</h3>
      {memory.error !== null && <ErrorLine error={memory.error} onRetry={() => void memory.refetch()} />}
      {memory.isPending && <SkeletonContent label={t('notesLoading')} />}
      {memory.data !== undefined && <>
        <p className="text-xs [overflow-wrap:anywhere] text-faint-foreground"><Ltr>{memory.data.home}</Ltr></p>
        <Keeping memory={memory.data} />
        {rows.length > 0 && <ul className="divide-y divide-border rounded-md border border-border">
          {rows.map(note => <NoteRow key={note.path} slug={slug} note={note}
            onEditing={(editing, written) => onCorrecting(now => [
              ...now.filter(other => other.note.path !== note.path), ...(editing ? [{ note, written }] : [])])}
            onForgotten={() => heading.current?.focus()} />)}
        </ul>}
        {memory.data.unread.length > 0 && <div role="group" aria-label={t('notesUnread')} className="space-y-1">
          <h4 className="text-xs font-medium text-warning">{t('notesUnread')}</h4>
          <ul className="space-y-1 text-xs text-muted-foreground">
            {memory.data.unread.map(({ path, reason, message }) => <li key={path} className="[overflow-wrap:anywhere]">
              <Ltr><code>{path}</code></Ltr>{' '}
              {reason === 'link' ? t('unreadLink') : reason === 'too_many' ? t('unreadTooMany') : t('unreadFailed')}
              {message !== '' && <>{' '}<Ltr>{message}</Ltr></>}
            </li>)}
          </ul>
        </div>}
      </>}
    </div>
  )
}

/** Never "nothing kept" while a part was not read, or when it keeps its notes in another place. */
function Keeping({ memory }: { memory: Memory }) {
  const t = useMessages(readingMessages)
  if (memory.keeping === 'elsewhere') return <p className="text-sm">{t('notesElsewhere')}</p>
  if (memory.keeping === 'off') return <p className="text-sm">{t('notesOff')}</p>
  return memory.notes.length === 0 && memory.unread.length === 0
    ? <p className="text-sm text-muted-foreground">{t('notesNone')}</p> : null
}
