// One job: what was said in any conversation that holds the words being searched, newest first.
import { useInfiniteQuery } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { MessageSquareQuote } from 'lucide-react'
import { useEffect } from 'react'
import { saidQuery, type SaidHit } from '@/api/said'
import { useMoment } from '@/app/moment'
import { useMessages } from '@/i18n'
import { paletteMessages } from './messages'
import { LETTERS, MOST, type FoundRow, type Read, type Source, useSettled } from './use-found'

/** Each read of Core's is a source of its own, so what the older conversations hold comes below what is drawn.
 * It goes on by itself until there is enough to show or nothing left to read. */
export function useSaid(typed: string, of: { project: (id: string) => string; agent: (slug: string) => string }): {
  name: string
  read: Read
  /** Everything there is to show of it is here. */
  ready: boolean
  parts: Source[]
} {
  const t = useMessages(paletteMessages)
  const navigate = useNavigate()
  const moment = useMoment()
  const asked = useSettled(typed) && typed.length >= LETTERS
  const said = useInfiniteQuery({ ...saidQuery(typed), enabled: asked })
  const pages = said.data?.pages ?? []
  const { hasNextPage, isFetchingNextPage, isError, fetchNextPage } = said
  const wanting = hasNextPage && pages.reduce((all, page) => all + page.hits.length, 0) < MOST
  const readOn = asked && wanting && !isFetchingNextPage && !isError
  useEffect(() => { if (readOn) void fetchNextPage() }, [readOn, fetchNextPage])

  const row = (hit: SaidHit): FoundRow => ({
    id: `${hit.thread_id} ${hit.ordinal}`, icon: MessageSquareQuote, label: hit.excerpt, marks: hit.marks,
    under: [hit.title, hit.by === 'person' ? t('byYou') : hit.agent === null ? t('byAgent') : of.agent(hit.agent), moment(hit.at)],
    project: hit.agent === null ? of.project(hit.project_id) : 'AYLUL',
    open: () => navigate({ to: '/projects/$projectId/threads/$threadId', params: { projectId: hit.project_id, threadId: hit.thread_id }, hash: `entry-${hit.ordinal}` }),
  })
  const name = t('said')
  return {
    name, read: said, ready: asked && said.data !== undefined && !wanting,
    parts: !asked ? [] : pages.map((page, index) => ({
      id: `said ${index}`, name, read: said, ready: true, find: () => {
        const room = Math.max(0, MOST - pages.slice(0, index).reduce((all, one) => all + one.hits.length, 0))
        return { rows: page.hits.slice(0, room).map(row), more: page.hits.length > room || (page.next !== null && page.hits.length === room) }
      },
    })),
  }
}
