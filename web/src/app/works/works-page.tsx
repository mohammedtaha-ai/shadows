// One job: a project's works in one list, the ones that wait for the person first.

import { useQuery } from '@tanstack/react-query'
import { getRouteApi, Link } from '@tanstack/react-router'
import { useState } from 'react'
import { standingQuery } from '@/api/standing'
import { type Work, worksQuery } from '@/api/works'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { useAgo } from '../home'
import { Nothing, rowClass, Rows, Section } from '../home/section'
import { ProjectPageFrame } from '../project/page-frame'
import { ReadLine } from '../read-line'
import { LookIcon } from '../task-state-mark'
import { useHeldWord } from './held-word'
import { listMessages } from './list-messages'
import { WorkName } from './work-name'
import { standingOf, useWorkStandingWord, WORK_LOOK, type WorkStanding } from './work-state'

const route = getRouteApi('/projects/$projectId/works')

const GROUPS: readonly { title: 'waits' | 'going' | 'inside' | 'outside' | 'gone'; holds: readonly WorkStanding[]; shown: number }[] = [
  { title: 'waits', holds: ['ready', 'held', 'yours', 'unknown'], shown: Infinity },
  { title: 'going', holds: ['opening', 'open', 'checking', 'applying'], shown: Infinity },
  { title: 'inside', holds: ['applied', 'applied_over'], shown: 8 },
  { title: 'outside', holds: ['undone', 'rejected'], shown: 8 },
  { title: 'gone', holds: ['deleted'], shown: 0 },
]

export function WorksPage() {
  const t = useMessages(listMessages)
  const { projectId } = route.useParams()
  const read = useQuery(worksQuery(projectId))
  const standing = useQuery(standingQuery)
  /** A finished attempt nobody judged: its work is still open, and it waits for the person. */
  const finished = new Set(standing.data?.projects.find(entry => entry.project_id === projectId)?.waiting.flatMap(row => row.kind === 'result' ? row.at.work_id ?? [] : []))
  // The newest first: `number` counts them in the order they were made.
  const works = [...read.data ?? []].sort((a, b) => b.number - a.number)
  return (
    <ProjectPageFrame projectId={projectId} page="works">
      {read.isPending ? <SkeletonContent label={t('reading')} /> : <ReadLine read={read} unread={t('unread')} />}
      {read.data?.length === 0 && <Nothing>{t('none')}</Nothing>}
      {GROUPS.map(({ title, holds, shown }) => {
        const held = works.filter(work => holds.includes(standingOf(work, finished.has(work.id))))
        return held.length > 0 && <Group key={title} title={t(title)} works={held} finished={finished} shown={shown} />
      })}
    </ProjectPageFrame>
  )
}

function Group({ title, works, finished, shown }: { title: string; works: readonly Work[]; finished: ReadonlySet<string>; shown: number }) {
  const t = useMessages(listMessages)
  const [all, setAll] = useState(false)
  const rows = all ? works : works.slice(0, shown)
  return (
    <Section title={title}>
      {rows.length > 0 && <Rows>{rows.map(work => <WorkRow key={work.id} work={work} finished={finished.has(work.id)} />)}</Rows>}
      {rows.length < works.length && <button type="button" onClick={() => setAll(true)}
        className="rounded-sm text-sm text-muted-foreground underline underline-offset-2 outline-none hover:no-underline focus-visible:ring-2 focus-visible:ring-ring">
        {t(rows.length === 0 ? 'showAll' : 'more', { n: works.length - rows.length })}</button>}
    </Section>
  )
}

function WorkRow({ work, finished }: { work: Work; finished: boolean }) {
  const t = useMessages(listMessages)
  const word = useWorkStandingWord()
  const held = useHeldWord()
  const ago = useAgo()
  const standing = standingOf(work, finished)
  const obstacle = standing === 'held' ? held(work.reason!.kind) : undefined
  return (
    <li>
      <Link to="/projects/$projectId/works/$workId" params={{ projectId: work.project_id, workId: work.id }} className={rowClass}>
        <LookIcon look={WORK_LOOK[standing]} className="size-4" />
        <span className="min-w-0 flex-1 space-y-0.5">
          <span className="block text-sm font-medium"><WorkName work={work} clip /></span>
          <span className="block text-xs text-muted-foreground">
            {word(standing)}{obstacle !== undefined && <>: {obstacle}</>}
          </span>
        </span>
        <time dateTime={work.updated_at} title={t('at', { when: ago(work.updated_at) })} className="shrink-0 text-xs text-muted-foreground">{ago(work.updated_at)}</time>
      </Link>
    </li>
  )
}
