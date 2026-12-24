// Missing harness figures stay unknown so the UI never presents an estimate as reported usage.

import type { Operation } from '@/api/threads'
import { activityMessages } from './activity-messages'
import { inEnglish, type Say } from './say'

const english = inEnglish(activityMessages)

/** The session's context use as last reported; either may be missing. */
export interface ContextFigures {
  contextUsed: number | null
  contextWindow: number | null
}

/** Context as a share of the window, or `null` unless both were reported and
 * the window is usable. */
export function contextShown(
  used: number | null,
  window: number | null,
): { used: number; window: number; percent: number } | null {
  if (used === null || window === null || window <= 0) return null
  return { used, window, percent: Math.round((used / window) * 100) }
}

/** `126.8k`, `1M`, `950`: one decimal at most, none when it is zero. */
export function formatTokens(n: number): string {
  const short = (value: number, unit: string) => `${Number(value.toFixed(1))}${unit}`
  if (n >= 1_000_000) return short(n / 1_000_000, 'M')
  if (n >= 1_000) return short(n / 1_000, 'k')
  return String(n)
}

/** How long until `resetsAt` (Unix seconds) from `now` (Unix seconds), in
 * the two largest units: `3d21h`, `4h18m`, `7m`. */
export function resetIn(resetsAt: number, now: number, say: Say<keyof (typeof activityMessages)['en']> = english): string {
  const minutes = Math.floor((resetsAt - now) / 60)
  if (minutes <= 0) return say('resetNow')
  const days = Math.floor(minutes / 1440)
  const hours = Math.floor((minutes % 1440) / 60)
  if (days > 0) return say('resetDays', { d: days, h: hours })
  if (hours > 0) return say('resetHours', { h: hours, m: minutes % 60 })
  return say('resetMinutes', { m: minutes })
}

/** The context the newest turn that reported one ended with (operations
 * newest first), or `null`. */
export function latestContext(operations: readonly Operation[]): ContextFigures | null {
  for (const operation of operations) {
    const invocation = operation.invocation
    if (invocation == null) continue
    if (invocation.context_used !== null || invocation.context_window !== null) {
      return { contextUsed: invocation.context_used, contextWindow: invocation.context_window }
    }
  }
  return null
}
