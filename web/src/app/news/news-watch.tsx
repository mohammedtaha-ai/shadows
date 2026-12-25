// One job: keeping the reading of every project alive behind any page, and telling a person what changed in it.
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useLocation } from '@tanstack/react-router'
import { useEffect, useRef, useState } from 'react'
import { projectsQuery } from '@/api/projects'
import { invalidateStanding } from '@/api/standing'
import { type Day, FollowProjects, useStanding } from '@/app/home'
import { useMessages } from '@/i18n'
import { retryProjectStreams, useProjectConnection } from '@/stream'
import { useInFront } from './in-front'
import { newsMessages } from './messages'
import { newsOf } from './news'
import { useNewsWords } from './news-words'
import { signOf, useTabSign } from './tab-sign'
import { useNewsPlace, useNotifications } from './use-notifications'

export function News() {
  const { read, day } = useStanding()
  useTabSign(signOf(day, read.isError))
  useInFront(useLocation().pathname)
  useNotifications(day, read.data?.read_at)
  useLostDaemon(read.dataUpdatedAt)
  return (
    <>
      <FollowProjects />
      <NeedsYou day={day} />
    </>
  )
}

/** A daemon that is gone sends no event, so its silence would pass for "nothing new". */
function useLostDaemon(readAt: number) {
  const client = useQueryClient()
  const connection = useProjectConnection(useQuery(projectsQuery).data?.[0]?.id)
  useEffect(() => {
    if (connection === 'reconnecting') void invalidateStanding(client)
  }, [client, connection])
  // The streams gave up; a reading that came since says there is a daemon again.
  const gaveUpAt = useRef<number | null>(null)
  useEffect(() => {
    if (connection !== 'failed') gaveUpAt.current = null
    else if (gaveUpAt.current === null) gaveUpAt.current = readAt
    else if (readAt > gaveUpAt.current) retryProjectStreams(client)
  }, [client, connection, readAt])
}

/** For a screen reader: only what begins to wait, and that nothing does any more. */
function NeedsYou({ day }: { day: Day | undefined }) {
  const t = useMessages(newsMessages)
  const words = useNewsWords()
  const { path } = useNewsPlace()
  const here = useLocation().pathname
  const known = useRef<ReadonlySet<string> | null>(null)
  const [said, setSaid] = useState({ turn: 0, text: '' })

  const hear = (day: Day) => {
    const waiting = newsOf(day).filter(item => item.row.list === 'waiting')
    const before = known.current
    // What could not be read is not gone.
    known.current = new Set([...waiting.map(item => item.id), ...day.unread.length > 0 ? before ?? [] : []])
    if (before === null) return
    // The page a person is on tells of its own.
    const fresh = waiting.filter(item => !before.has(item.id) && path(item) !== here)
    const text = fresh.length > 0 ? words(fresh, { titles: false }).title
      : before.size > 0 && known.current.size === 0 ? t('nothingWaits') : null
    if (text !== null) setSaid(({ turn }) => ({ turn: turn + 1, text }))
  }
  const latest = useRef(hear)
  useEffect(() => { latest.current = hear })
  useEffect(() => { if (day !== undefined) latest.current(day) }, [day])

  // The same words twice are two events: a new element is heard again.
  return <div role="status" data-news className="sr-only"><p key={said.turn}>{said.text}</p></div>
}
