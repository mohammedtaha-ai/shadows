// One job: what came to a project since the person last looked at it, over everything else there.
import type { UseQueryResult } from '@tanstack/react-query'
import { CircleAlert } from 'lucide-react'
import { useState } from 'react'
import type { Recent, RecentChange, RecentPart } from '@/api/recent'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { ReadLine } from '../read-line'
import { sharedMessages } from '../shared-messages'
import { useClock } from './ago'
import { changesMessages } from './changes-messages'
import type { Look } from './last-look'
import { rowId } from './feed'
import { ChangeRow } from './change-row'
import { Rows, Section } from './section'
import { missingChanges } from './visit'

const SHOWN = 5

const PART = { activity: 'partActivity', plans: 'partPlans', tasks: 'partTasks', questions: 'partQuestions', decisions: 'partDecisions' } as const

/** A first visit has no look to tell from, and says nothing. `returned` is the row the person comes back to. */
export function WhatChanged({ projectId, look, read, returned }: {
  projectId: string; look: Look | null; read: UseQueryResult<Recent>; returned: string | null
}) {
  const t = useMessages(changesMessages)
  const clock = useClock()
  const row = read.data?.projects.find(one => one.project_id === projectId)
  // A look past everything recorded was kept under another database.
  if (look === null || (read.data !== undefined && read.data.upto < look.upto)) return null
  const time = clock(look.at)
  if (read.data === undefined) return <ReadLine read={read} reading={t('reading')} unread={t('unread')} />
  if (row === undefined) return null
  const lost = missingChanges(read.data, row)
  const { items, more } = row.changes ?? { items: [], more: 0 }
  return (
    <div className="space-y-2">
      <ReadLine read={read} />
      {lost.length > 0 && <Missing parts={lost} read={read} />}
      {items.length === 0
        ? lost.length === 0 && <p role="status" className="text-xs text-muted-foreground">{t('nothing', { time })}</p>
        : <Section title={t('title')} count={items.length} aside={<span className="text-muted-foreground">{t('since', { time })}</span>}>
          <Changes projectId={projectId} items={items} returned={returned} />
          {more > 0 && <p className="text-xs text-muted-foreground">{t('older', { n: more })}</p>}
          <p className="text-2xs text-muted-foreground">{t('kept')}</p>
        </Section>}
    </div>
  )
}

const idOf = (change: RecentChange) => rowId(change.kind, change.at)

function Changes({ projectId, items, returned }: { projectId: string; items: readonly RecentChange[]; returned: string | null }) {
  const t = useMessages(changesMessages)
  // Opened again where the person left the page by a row that was folded away.
  const [all, setAll] = useState(() => items.slice(SHOWN).some(item => idOf(item) === returned))
  return (
    <>
      <Rows>{(all ? items : items.slice(0, SHOWN)).map(item => <ChangeRow key={idOf(item)} projectId={projectId} change={item} />)}</Rows>
      {items.length > SHOWN && (
        <Button size="sm" variant="ghost" aria-expanded={all} onClick={() => setAll(!all)}>{all ? t('fewer') : t('all', { n: items.length })}</Button>
      )}
    </>
  )
}

function Missing({ parts, read }: { parts: readonly RecentPart[]; read: UseQueryResult<Recent> }) {
  const t = useMessages(changesMessages)
  const retry = useMessages(sharedMessages)('retry')
  const names = [...new Set(parts)].map(part => t(part in PART ? PART[part as keyof typeof PART] : 'partOther'))
  return (
    <p role="status" className="flex items-start gap-1.5 text-xs text-muted-foreground">
      <CircleAlert aria-hidden className="mt-px size-3.5 shrink-0 text-warning" />
      <span>{t('partsUnread', { parts: names.join(t('comma')) })}</span>
      <button type="button" onClick={() => void read.refetch({ cancelRefetch: false })} disabled={read.isFetching}
        className="shrink-0 rounded-sm text-foreground underline underline-offset-2 outline-none hover:no-underline focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-60">
        {retry}
      </button>
    </p>
  )
}
