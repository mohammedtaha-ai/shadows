// One job: the line that says a list could not be read, with the way to read it again.
import type { UseQueryResult } from '@tanstack/react-query'
import { cn } from 'cn'
import { CircleAlert } from 'lucide-react'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { homeMessages } from '../home-messages'
import { sharedMessages } from '../shared-messages'

type Read = Pick<UseQueryResult, 'data' | 'error' | 'isFetching' | 'refetch'>

/** Draws nothing while every read holds. A list read before a failed refresh stays where it
 * is, so the line then says only that it is old. `words` names what is missing in a narrow
 * place; without them the daemon's own reason shows. Retrying asks only for what failed. */
export function UnreadLine({ reads, words, className }: { reads: readonly Read[]; words?: string; className?: string }) {
  const t = useMessages(homeMessages)
  const shared = useMessages(sharedMessages)
  const failed = reads.filter(read => read.error !== null)
  if (failed.length === 0) return null
  const lost = failed.find(read => read.data === undefined)
  const error = (lost ?? failed[0]!).error!
  const retry = () => { for (const read of failed) void read.refetch({ cancelRefetch: false }) }
  if (lost !== undefined && words === undefined) return <ErrorLine error={error} onRetry={retry} />
  return (
    <p role="status" title={error.message} className={cn('flex items-start gap-1.5 text-start text-xs text-muted-foreground', className)}>
      <CircleAlert aria-hidden className="mt-px size-3.5 shrink-0 text-warning" />
      <span>{lost === undefined ? t('notRefreshed') : words}</span>
      <button type="button" onClick={retry} disabled={failed.some(read => read.isFetching)}
        className="shrink-0 rounded-sm text-foreground underline underline-offset-2 outline-none hover:no-underline focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-60">
        {shared('retry')}
      </button>
    </p>
  )
}
