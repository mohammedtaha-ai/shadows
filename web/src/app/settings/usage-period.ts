export type UsagePeriod = 'today' | '7d' | '30d' | 'month'

export function usageRange(period: UsagePeriod, now: Date): { from: string; to: string } {
  const end = now.getTime()
  const start = period === 'today' ? new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime()
    : period === 'month' ? new Date(now.getFullYear(), now.getMonth(), 1).getTime() : end - (period === '7d' ? 7 : 30) * 86400000
  return { from: new Date(start).toISOString(), to: new Date(Math.max(end, start + 1)).toISOString() }
}

/** The periods in the order the picker lists them, each with its catalog key. */
export const USAGE_PERIODS = [
  { value: 'today', key: 'today' },
  { value: '7d', key: 'last7' },
  { value: '30d', key: 'last30' },
  { value: 'month', key: 'thisMonth' },
] as const satisfies readonly { value: UsagePeriod; key: 'today' | 'last7' | 'last30' | 'thisMonth' }[]
