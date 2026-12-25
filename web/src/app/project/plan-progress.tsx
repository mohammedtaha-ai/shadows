// One job: how much of one plan is done, as a bar and a count.
import { useQuery } from '@tanstack/react-query'
import { CircleAlert } from 'lucide-react'
import { planProgressQuery, type PlanListing } from '@/api/workflows'
import { Ltr, useMessages } from '@/i18n'
import { projectMessages } from './messages'

/** Progress that was not read is marked, never drawn as none. The mark is no button, since
 * the bar sits inside links; the list around it offers the way to read again. */
export function PlanProgressBar({ plan }: { plan: PlanListing }) {
  const t = useMessages(projectMessages)
  const { data: rows, error } = useQuery(planProgressQuery(plan.id, plan.version))
  const unread = error !== null && <span role="img" aria-label={t('progressUnread')} title={t('progressUnread')} className="shrink-0 text-warning">
    <CircleAlert aria-hidden className="size-3.5" />
  </span>
  if (rows === undefined) return unread || <span role="img" aria-label={t('readingProgress')} className="shrink-0 text-xs text-muted-foreground">…</span>
  const done = rows.filter(row => row.done).length
  return (
    <span className="flex shrink-0 items-center gap-2 text-xs text-muted-foreground tabular-nums">
      {unread}
      <span role="progressbar" aria-label={t('tasksDone')} aria-valuemin={0} aria-valuemax={rows.length} aria-valuenow={done}
        className="h-1.5 w-20 overflow-hidden rounded-full bg-muted max-sm:hidden">
        <span className="block h-full bg-success" style={{ width: rows.length === 0 ? 0 : `${(done / rows.length) * 100}%` }} />
      </span>
      <Ltr>{done}/{rows.length}</Ltr>
    </span>
  )
}
