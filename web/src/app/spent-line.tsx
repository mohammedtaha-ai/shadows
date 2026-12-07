import type { Spent } from '@/api/runs'

const compact = new Intl.NumberFormat('en', { notation: 'compact', maximumFractionDigits: 1 })
const count = (value: number) => compact.format(value).toLowerCase()

function duration(seconds: number): string {
  if (seconds < 60) return `${seconds}s`
  return `${Math.floor(seconds / 60)}m ${seconds % 60}s`
}

/** Core's measured values for an attempt or a plan total. */
export function SpentLine({ spent, work, checkWait, check, partial = false, unknown = 0 }: {
  spent: Spent; work?: number | null; checkWait?: number | null; check?: number | null
  partial?: boolean; unknown?: number
}) {
  const { tokens, tool_calls: calls } = spent
  const parts = tokens === null ? ['Tokens unknown'] : [
    `${count(tokens.output)} out`, `${count(tokens.input)} in`,
    `${count(tokens.cache_read)} cache read`, `${count(tokens.cache_write)} cache write`,
  ]
  parts.push(calls === null ? 'Tool calls unknown' : `${count(calls)} tool ${calls === 1 ? 'call' : 'calls'}`)
  if (work != null) parts.push(`${duration(work)} work`)
  if (checkWait != null && check != null) parts.push(`checks waited ${duration(checkWait)}, ran ${duration(check)}`)
  else if (checkWait != null) parts.push(`checks waited ${duration(checkWait)}`)
  else if (check != null) parts.push(`checks ran ${duration(check)}`)
  if (partial) parts.push('so far')
  if (unknown > 0) parts.push(`${unknown} unknown`)
  return <p className="text-xs tabular-nums text-muted-foreground">{parts.join(' · ')}</p>
}
