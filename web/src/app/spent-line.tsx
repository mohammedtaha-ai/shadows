import { formatNumber, tr } from '@/i18n'
import type { Spent } from '@/api/runs'

const count = (value: number) => formatNumber(value, { notation: 'compact', maximumFractionDigits: 1 }).toLowerCase()

function duration(seconds: number): string {
  if (seconds < 60) return tr('common.seconds', { seconds })
  return tr('common.minutesSeconds', { minutes: Math.floor(seconds / 60), seconds: seconds % 60 })
}

/** Core's measured values for an attempt or a plan total. */
export function SpentLine({ spent, work, checkWait, check, partial = false, unknown = 0 }: {
  spent: Spent; work?: number | null; checkWait?: number | null; check?: number | null
  partial?: boolean; unknown?: number
}) {
  const { tokens, tool_calls: calls } = spent
  const parts = tokens === null ? [tr('common.tokensUnknown')] : [
    tr('common.tokensOut', { tokens: count(tokens.output) }), tr('common.tokensIn', { tokens: count(tokens.input) }),
    tr('common.cacheRead', { cache_read: count(tokens.cache_read) }), tr('common.cacheWrite', { cache_write: count(tokens.cache_write) }),
  ]
  parts.push(calls === null ? tr('common.toolCallsUnknown') : tr('common.toolCalls', { count: calls, calls: count(calls) }))
  if (work != null) parts.push(tr('common.workTook', { time: duration(work) }))
  if (checkWait != null && check != null) parts.push(tr('common.checksWaitedRan', { waited: duration(checkWait), ran: duration(check) }))
  else if (checkWait != null) parts.push(tr('common.checksWaited', { waited: duration(checkWait) }))
  else if (check != null) parts.push(tr('common.checksRan', { ran: duration(check) }))
  if (partial) parts.push(tr('common.soFar'))
  if (unknown > 0) parts.push(tr('common.spentUnknown', { count: unknown }))
  return <p className="text-xs tabular-nums text-muted-foreground">{parts.join(' · ')}</p>
}
