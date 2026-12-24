// Task, access and plan state wording in the current language, for the design screens.
import type { Say } from './waiting-item'

const ATTEMPTS = {
  running: 'attemptRunning', committed: 'attemptCommitted', failed: 'attemptFailed',
  stopped: 'attemptStopped', interrupted: 'attemptInterrupted',
} as const
const ACCESS = { read: 'accessRead', write: 'accessWrite', read_write: 'accessReadWrite' } as const

/** A task's status, as `taskStatusLabel` words it in English. */
export function taskStatusText(task: { done: boolean; attempt: keyof typeof ATTEMPTS | null }, t: Say): string {
  return task.done ? t('taskDone') : task.attempt !== null ? t(ATTEMPTS[task.attempt]) : t('taskNotStarted')
}

/** A task's access, as `accessLabel` words it in English. */
export function accessText(access: keyof typeof ACCESS, t: Say): string {
  return t(ACCESS[access])
}

/** "Draft v2" or "Approved v1", as `stateLabel` words it in English. */
export function planStateText(plan: { state: string; version: number }, t: Say): string {
  return t(plan.state === 'Frozen' ? 'planApproved' : 'planDraft', { version: plan.version })
}
