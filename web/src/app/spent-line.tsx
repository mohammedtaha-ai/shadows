import type { Spent } from '@/api/runs'
import { useMessages } from '@/i18n'
import { tasksMessages } from './tasks-messages'

const compact = new Intl.NumberFormat('en', { notation: 'compact', maximumFractionDigits: 1 })
const count = (value: number) => compact.format(value).toLowerCase()

/** Core's measured values for an attempt or a plan total. */
export function SpentLine({ spent, work, checkWait, check, partial = false, unknown = 0 }: {
  spent: Spent; work?: number | null; checkWait?: number | null; check?: number | null
  partial?: boolean; unknown?: number
}) {
  const t = useMessages(tasksMessages)
  const duration = (seconds: number): string => seconds < 60
    ? t('durSeconds', { n: seconds })
    : t('durMinutes', { minutes: Math.floor(seconds / 60), seconds: seconds % 60 })
  const { tokens, tool_calls: calls } = spent
  const parts = tokens === null ? [t('spentTokensUnknown')] : [
    t('spentOut', { n: count(tokens.output) }), t('spentIn', { n: count(tokens.input) }),
    t('spentCacheRead', { n: count(tokens.cache_read) }), t('spentCacheWrite', { n: count(tokens.cache_write) }),
  ]
  parts.push(calls === null ? t('spentCallsUnknown') : t(calls === 1 ? 'spentCall' : 'spentCalls', { n: count(calls) }))
  if (work != null) parts.push(t('spentWork', { time: duration(work) }))
  if (checkWait != null && check != null) parts.push(t('spentChecksWaitedRan', { wait: duration(checkWait), ran: duration(check) }))
  else if (checkWait != null) parts.push(t('spentChecksWaited', { wait: duration(checkWait) }))
  else if (check != null) parts.push(t('spentChecksRan', { ran: duration(check) }))
  if (partial) parts.push(t('spentSoFar'))
  if (unknown > 0) parts.push(t('spentUnknown', { n: unknown }))
  return <p className="text-xs tabular-nums text-muted-foreground">{parts.join(' · ')}</p>
}
