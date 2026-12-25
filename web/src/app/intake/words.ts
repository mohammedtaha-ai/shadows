// One job: how an intake's numbers and places are said.
import type { Intake, IntakeChoice } from '@/api/intake'

export function tokens(count: number): string {
  return count >= 1_000_000 ? `${(count / 1_000_000).toFixed(1)}M` : `${Math.max(1, Math.round(count / 1000))}k`
}
export const many = (count: number, one: string, more = `${one}s`) => `${count} ${count === 1 ? one : more}`

/** The path and first line of `path`, `path:line` or `path:line-line`. */
export function placeOf(at: string): { path: string; line?: number } {
  const found = /^(.*?):(\d+)(?:-\d+)?$/u.exec(at)
  return found === null ? { path: at } : { path: found[1]!, line: Number(found[2]) }
}

export const read = (view: Intake) => view.areas.filter(area => area.state === 'read').length

/** Where the intake still concerns the person: it asks something, works, or has a report. */
export const matters = (view: Intake | undefined) => view !== undefined &&
  (view.report !== null || ['offered', 'reading', 'stopped', 'report', 'choice', 'recording'].includes(view.state))

export const CHOSEN: Record<IntakeChoice, string> = {
  keep: 'Keep it as it is', new_only: 'Order for new work', reorder: 'Put all of it in order',
}
