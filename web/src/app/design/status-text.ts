// Access and plan state wording in the current language, for the design screens.
import type { Say } from './waiting-item'

const ACCESS = { read: 'accessRead', write: 'accessWrite', read_write: 'accessReadWrite' } as const

/** What a task may do in the part or the outcome it is listed under. */
export function accessText(access: keyof typeof ACCESS, t: Say): string {
  return t(ACCESS[access])
}

/** "Draft v2" or "Approved v1", as `stateLabel` words it in English. */
export function planStateText(plan: { state: string; version: number }, t: Say): string {
  return t(plan.state === 'Frozen' ? 'planApproved' : 'planDraft', { version: plan.version })
}
