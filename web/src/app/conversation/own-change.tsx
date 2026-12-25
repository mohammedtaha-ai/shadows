// One job: where a change the agent made apart stands, and what the person does with it, on its card in the conversation.

import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { type ReactNode, useRef, useState } from 'react'
import type { OwnChange, ProjectChange } from '@/api/project-changes'
import { workQuery } from '@/api/works'
import { Button, buttonVariants } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { ReadLine } from '../read-line'
import { HeldNotice, PathList, RejectDialog, TakeIn, WorkStateMark } from '../works'
import { changeMessages } from './change-messages'

export function OwnChangeActions({ own, change, threadId, readOnly, children }: {
  own: OwnChange
  change: ProjectChange
  /** The conversation this card is in: a fork's copy tells of its source's work, which is decided there. */
  threadId: string
  readOnly: boolean
  /** More that can be done with it while it waits. */
  children?: ReactNode
}) {
  const t = useMessages(changeMessages)
  const home = useRef<HTMLDivElement>(null)
  const [refusing, setRefusing] = useState(false)
  const read = useQuery(workQuery(own.work))
  const work = read.data
  if (work === undefined) return <ReadLine read={read} reading={t('changeReading')} unread={t('changeUnread')} narrow />
  const ready = work.state === 'ready'
  const waits = ready && own.result !== null && work.result === own.result
  const offered = waits && !readOnly && work.reason?.kind !== 'checking' && work.owner.kind === 'thread' && work.owner.thread_id === threadId
  const guarded = change.weight?.tier === 'guarded'
  const review = (look: string) => (
    <Link to="/projects/$projectId/works/$workId" params={{ projectId: work.project_id, workId: work.id }} className={look}>{t('review')}</Link>
  )
  // The light change alone goes in without showing its files a second time.
  const seen = (change.weight?.tier === 'words' || change.weight?.tier === 'ordinary') && change.more === 0 ? change.paths : null
  return (
    <div ref={home} tabIndex={-1} className="space-y-2 rounded-sm border-t border-border/60 pt-2 outline-none focus-visible:ring-2 focus-visible:ring-ring">
      {own.unsettled.length > 0 && work.state === 'open' && <div className="space-y-1">
        <p>{t('bothLeft')}</p>
        <PathList label={t('bothLeft')} paths={own.unsettled} />
      </div>}
      {ready && !waits ? <p className="text-muted-foreground">{t('newer')}</p> : (
        <p className="flex flex-wrap items-center gap-x-2 gap-y-1">
          <WorkStateMark work={work} />
          {waits && <span className="text-muted-foreground">{t('asTheyWere')}</span>}
          {!offered && review('rounded-sm underline underline-offset-2 outline-none hover:no-underline focus-visible:ring-2 focus-visible:ring-ring')}
        </p>
      )}
      {waits && work.reason !== null && work.reason.kind !== 'checking' && <HeldNotice work={work} reason={work.reason} />}
      {offered && <div className="flex flex-wrap items-center gap-2">
        {guarded ? review(buttonVariants({ size: 'sm' })) : <>
          <TakeIn work={work} seen={seen} label={t('takeIn')} busy={t('takingIn')} home={home} />
          {review(buttonVariants({ size: 'sm', variant: 'outline' }))}
        </>}
        {children}
        <Button type="button" size="sm" variant="ghost" onClick={() => setRefusing(true)}>{t('notThis')}</Button>
      </div>}
      <RejectDialog work={work} open={refusing} home={home} onClose={() => setRefusing(false)} />
    </div>
  )
}
