// One job: how much of one plan is done, as a bar and a count.
import { useQuery } from '@tanstack/react-query'
import { planProgressQuery, type PlanListing } from '@/api/workflows'
import { useMessages } from '@/i18n'
import { projectMessages } from './messages'

export function PlanProgressBar({ plan }: { plan: PlanListing }) {
  const t = useMessages(projectMessages)
  const rows = useQuery(planProgressQuery(plan.id, plan.version)).data
  if (rows === undefined) return null
  const done = rows.filter(row => row.done).length
  return (
    <span className="flex shrink-0 items-center gap-2 text-xs text-muted-foreground tabular-nums">
      <span role="progressbar" aria-label={t('tasksDone')} aria-valuemin={0} aria-valuemax={rows.length} aria-valuenow={done}
        className="h-1.5 w-20 overflow-hidden rounded-full bg-muted max-sm:hidden">
        <span className="block h-full bg-success" style={{ width: rows.length === 0 ? 0 : `${(done / rows.length) * 100}%` }} />
      </span>
      {done}/{rows.length}
    </span>
  )
}
