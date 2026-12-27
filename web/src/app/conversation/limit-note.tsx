// One job: saying that a usage limit stopped the latest turn, and how to go on without waiting.
import { formatDate, tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import type { ReactNode } from 'react'
import { providersQuery } from '@/api/aylul-profiles'
import type { Operation } from '@/api/threads'

type Cut = NonNullable<Operation['limit']>

/** When the limit may lift, in the reader's own time; an estimate says so. */
function until(cut: Cut): string {
  if (cut.resets_at === null) return ''
  const at = new Date(cut.resets_at * 1000)
  const near = at.getTime() - Date.now() < 86_400_000
  const text = formatDate(at, near
    ? { hour: 'numeric', minute: '2-digit' }
    : { weekday: 'short', day: 'numeric', month: 'short', hour: 'numeric', minute: '2-digit' })
  return ` ${cut.reported ? tr('conversation.liftsAt', { time: text }) : tr('conversation.liftsAround', { time: text })}`
}

export function LimitNote({ cut, model, account, children }: {
  cut: Cut
  /** The model the stopped turn ran on, as its id: `provider:<slug>/<model>` for a saved provider's. */
  model: string | undefined
  /** What to call the account of a model that is no provider's: "your Claude Code account". */
  account: string
  children?: ReactNode
}) {
  const slug = /^provider:([^/]+)\//.exec(model ?? '')?.[1]
  const providers = useQuery({ ...providersQuery, enabled: slug !== undefined })
  const whose = slug === undefined ? account : providers.data?.find(provider => provider.slug === slug)?.name ?? slug
  return (
    <div role="status" className="flex flex-wrap items-center gap-2 rounded-lg border border-warning/40 bg-warning/10 px-3 py-2 text-xs">
      <span className="min-w-0 flex-1">{tr('conversation.theUsageLimitOfStoppedThisTurn', { whose, cut: until(cut) })}</span>
      {children}
    </div>
  )
}
