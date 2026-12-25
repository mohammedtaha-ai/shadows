// One job: the files a work changed, each with who wrote it and what changed in it one press away.

import { useQuery, type UseQueryResult } from '@tanstack/react-query'
import { cn } from 'cn'
import { ChevronRight } from 'lucide-react'
import { useId, useState } from 'react'
import { type Work, type WorkChanges, workDifferenceQuery, type WrittenFile } from '@/api/works'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { ReadLine } from '../read-line'
import { FileCount, FileKind, Writers } from './file-facts'
import { filesMessages } from './files-messages'
import { NoteCount } from './note-count'
import { NotedDifference, type Noting } from './noted-difference'
import { projectPath } from './project-path'

/** Rows drawn before the person asks for the rest. */
const DRAWN = 40

export function WorkFiles({ work, read, outside, noting }: {
  work: Work
  read: UseQueryResult<WorkChanges, Error>
  /** Files outside what was agreed, as the project's folder names them. */
  outside: readonly string[]
  noting: Noting
}) {
  const t = useMessages(filesMessages)
  const [all, setAll] = useState(false)
  const files = read.data?.files ?? []
  const shown = all ? files : files.slice(0, DRAWN)
  return (
    <section aria-label={t('files')} className="space-y-2">
      <h2 className="text-sm font-semibold">{t('files')}</h2>
      {read.isPending ? <SkeletonContent label={t('reading')} /> : <ReadLine read={read} unread={t('unread')} />}
      {read.data !== undefined && files.length === 0 && <p className="text-sm text-muted-foreground">{t(work.state === 'open' ? 'noneYet' : 'none')}</p>}
      {shown.length > 0 && <ul className="divide-y divide-border/70 rounded-xl border border-border bg-card">
        {shown.map(file => <FileRow key={file.path} work={work} file={file} noting={noting}
          edited={read.data?.uncommitted.includes(file.path) ?? false} outside={outside.includes(projectPath(work.prefix, file.path))} />)}
      </ul>}
      {shown.length < files.length && <button type="button" onClick={() => setAll(true)}
        className="rounded-sm text-sm underline underline-offset-2 outline-none hover:no-underline focus-visible:ring-2 focus-visible:ring-ring">{t('all', { n: files.length })}</button>}
    </section>
  )
}

function FileRow({ work, file, noting, edited, outside }: { work: Work; file: WrittenFile; noting: Noting; edited: boolean; outside: boolean }) {
  const t = useMessages(filesMessages)
  const [open, setOpen] = useState(false)
  const id = useId()
  return (
    <li>
      <button type="button" aria-expanded={open} aria-controls={id} onClick={() => setOpen(!open)}
        className="flex w-full flex-wrap items-baseline gap-x-3 gap-y-0.5 rounded-lg px-3 py-2 text-start outline-none hover:bg-muted/60 focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset">
        <ChevronRight aria-hidden className={cn('size-3.5 shrink-0 translate-y-0.5', open ? 'rotate-90' : 'rtl:-scale-x-100')} />
        <FileKind change={file.change} />
        <bdi dir="ltr" className="min-w-0 font-mono text-xs break-all">{projectPath(work.prefix, file.path)}</bdi>
        <FileCount file={file} />
        {outside && <span className="text-xs text-warning">{t('outside')}</span>}
        {edited && <span className="text-xs text-warning">{t('uncommitted')}</span>}
        <NoteCount workId={work.id} path={file.path} />
        <span className="ms-auto"><Writers writers={file.writers} /></span>
      </button>
      {open && <div id={id} className="px-3 pb-3"><Difference work={work} path={file.path} noting={noting} /></div>}
    </li>
  )
}

function Difference({ work, path, noting }: { work: Work; path: string; noting: Noting }) {
  const t = useMessages(filesMessages)
  const read = useQuery(workDifferenceQuery(work.id, path))
  if (read.isPending) return <SkeletonContent label={t('readingDifference')} />
  return <>
    <ReadLine read={read} unread={t('unreadDifference')} />
    {read.data?.state === 'unchanged' && <p className="text-sm text-muted-foreground">{t('same')}</p>}
    {read.data !== undefined && <NotedDifference work={work} path={path} difference={read.data} noting={noting} />}
  </>
}
