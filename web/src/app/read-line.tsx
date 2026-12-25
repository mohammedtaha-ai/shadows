// One job: how far a read got: being read, could not be read, or read earlier and not since.

import type { UseQueryResult } from '@tanstack/react-query'
import { cn } from 'cn'
import { CircleAlert } from 'lucide-react'
import { useMessages } from '@/i18n'
import { ErrorLine } from './error-line'
import { useMoment } from './moment'
import { sharedMessages } from './shared-messages'

type Read = Pick<UseQueryResult<unknown, Error>, 'data' | 'error' | 'dataUpdatedAt' | 'refetch'> & { isFetching?: boolean }

/** Draws nothing while the newest answers are on the page. `reading` and `unread` say what was asked for,
 * so neither a slow read nor a failed one looks like an empty answer; what was read before a failed
 * refresh stays where it is, and the line says how old it is. Retrying asks only for what failed. */
export function ReadLine({ read, reading, unread, narrow = false, className }: {
  /** One read, or several that fill one place together. */
  read: Read | readonly Read[]
  reading?: string
  unread?: string
  /** One short line: the daemon's own reason is left to its title. */
  narrow?: boolean
  className?: string
}) {
  const t = useMessages(sharedMessages)
  const moment = useMoment()
  const reads: readonly Read[] = 'refetch' in read ? [read] : read
  const failed = reads.filter(one => one.error !== null)
  if (failed.length === 0) {
    return reading !== undefined && reads.some(one => one.data === undefined)
      ? <p role="status" className={cn('text-xs text-muted-foreground', className)}>{reading}</p> : null
  }
  const lost = failed.find(one => one.data === undefined)
  const error = (lost ?? failed[0]!).error!
  const words = lost === undefined ? t('readEarlier', { time: moment(Math.min(...failed.map(one => one.dataUpdatedAt))) }) : unread
  const retry = () => { for (const one of failed) void one.refetch({ cancelRefetch: false }) }
  if (narrow && words !== undefined) {
    return (
      <p role="status" title={error.message} className={cn('flex items-start gap-1.5 text-start text-xs text-muted-foreground', className)}>
        <CircleAlert aria-hidden className="mt-px size-3.5 shrink-0 text-warning" />
        <span>{words}</span>
        <button type="button" onClick={retry} disabled={failed.some(one => one.isFetching)}
          className="shrink-0 rounded-sm text-foreground underline underline-offset-2 outline-none hover:no-underline focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-60">
          {t('retry')}
        </button>
      </p>
    )
  }
  return (
    <div className={cn('space-y-1', className)}>
      {words !== undefined && <p className="text-xs text-warning">{words}</p>}
      <ErrorLine error={error} onRetry={retry} />
    </div>
  )
}
