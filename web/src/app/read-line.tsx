// One job: how far a read got: being read, could not be read, or read earlier and not since.

import type { UseQueryResult } from '@tanstack/react-query'
import { useMessages } from '@/i18n'
import { ErrorLine } from './error-line'
import { useMoment } from './moment'
import { sharedMessages } from './shared-messages'

/** Draws nothing while the newest answer is on the page. `reading` and `unread` say what was asked for,
 * so neither a slow read nor a failed one looks like an empty answer. */
export function ReadLine({ read, reading, unread }: {
  read: Pick<UseQueryResult<unknown, Error>, 'data' | 'error' | 'dataUpdatedAt' | 'refetch'>; reading: string; unread: string
}) {
  const t = useMessages(sharedMessages)
  const moment = useMoment()
  if (read.error === null) {
    return read.data === undefined ? <p role="status" className="text-xs text-muted-foreground">{reading}</p> : null
  }
  return (
    <div className="space-y-1">
      <p className="text-xs text-warning">
        {read.data === undefined ? unread : t('readEarlier', { time: moment(read.dataUpdatedAt) })}
      </p>
      <ErrorLine error={read.error} onRetry={() => { void read.refetch() }} />
    </div>
  )
}
