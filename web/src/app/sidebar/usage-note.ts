// One job: the account menu's one line on how full the CLI accounts' limits are.

import type { HarnessInfo } from '@/api/harnesses'

/** The fullest window any CLI reported that has not reset since: its share, when
 * it resets and whose it is. `null` when none reported one, never an estimate. */
export function usageNote(harnesses: readonly HarnessInfo[], now: number, locale: string):
  { label: string; percent: number; when: string } | null {
  let fullest: { label: string; utilization: number; resets_at: number } | null = null
  for (const { label, limits } of harnesses) {
    for (const window of [limits?.five_hour, limits?.seven_day]) {
      if (window == null || window.resets_at <= now) continue
      if (fullest === null || window.utilization > fullest.utilization) fullest = { label, ...window }
    }
  }
  if (fullest === null) return null
  const soon = fullest.resets_at - now < 86_400
  return {
    label: fullest.label,
    percent: Math.round(fullest.utilization * 100),
    when: new Date(fullest.resets_at * 1000)
      .toLocaleString(locale, soon ? { hour: 'numeric', minute: '2-digit' } : { weekday: 'short' }),
  }
}
