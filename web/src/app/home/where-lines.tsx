// One job: where a project is, what comes next and when there was last work, in three short lines.
import type { UseQueryResult } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import type { components } from '@/api/schema'
import type { Recent } from '@/api/recent'
import { useMessages } from '@/i18n'
import { useMoment } from '../moment'
import type { Day } from './feed'
import { useWhere } from './where'
import { whereMessages } from './where-messages'

/** A reading that failed before it ever came is for the line that offers to read it again. */
export function WhereLines({ projectId, recent, day, stage }: {
  projectId: string; recent: UseQueryResult<Recent>; day: Day | undefined; stage: components['schemas']['Stage'] | undefined
}) {
  const t = useMessages(whereMessages)
  const where = useWhere()
  const moment = useMoment()
  const row = recent.data?.projects.find(one => one.project_id === projectId)
  const next = where.next(projectId, row, day, stage)
  return (
    <div className="space-y-1 text-xs text-muted-foreground empty:hidden">
      {recent.isPending && <p role="status">{t('reading')}</p>}
      {row !== undefined && <p className="text-sm text-foreground">{where.place(row, day)}</p>}
      {next !== null && (
        <p className="flex gap-1">
          <span className="shrink-0">{where.who(next)}</span>
          <Link {...next.to} dir={next.title ? 'auto' : undefined} title={next.title ? next.what : undefined}
            className={`rounded-sm text-foreground underline-offset-2 outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring/60 ${next.title ? 'block w-fit min-w-0 truncate' : 'min-w-0'}`}>
            {next.what}
          </Link>
        </p>
      )}
      {row !== undefined && (
        <p title={row.last_at === null ? undefined : moment(row.last_at * 1000)}>
          {where.last(row, recent.data!.unread.map(({ part }) => part), day)}
        </p>
      )}
    </div>
  )
}
