export type UsagePeriod = '7d' | '30d' | 'month'

/** From a local midnight to now, so each of the period's days is a whole bar; today is one of them. */
export function usageRange(period: UsagePeriod, now: Date): { from: string; to: string } {
  const end = now.getTime()
  const first = period === 'month' ? 1 : now.getDate() - (period === '7d' ? 6 : 29)
  const start = new Date(now.getFullYear(), now.getMonth(), first).getTime()
  return { from: new Date(start).toISOString(), to: new Date(Math.max(end, start + 1)).toISOString() }
}
