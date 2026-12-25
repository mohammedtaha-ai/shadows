// One job: when the person last looked at each project, kept in this browser alone.
import type { Recent } from '@/api/recent'

const KEY = 'shadows.project-looks'
/** Coming back sooner is the same visit: a person who opened one change finds the others still listed. */
const VISIT = 30 * 60_000
/** A web address holds no more of them. */
const ASKED = 100

/** Up to which recorded event a project was seen, and when, in milliseconds. */
export interface Look { readonly upto: number; readonly at: number }

/** `before` is what the visit under way tells the changes from; null on the first one. */
interface Kept { readonly seen: Look; readonly before: Look | null }

const isLook = (value: unknown): value is Look =>
  typeof value === 'object' && value !== null && 'upto' in value && Number.isSafeInteger(value.upto) && 'at' in value && typeof value.at === 'number'

function read(): Record<string, Kept> {
  try {
    const kept: unknown = JSON.parse(window.localStorage.getItem(KEY) ?? '{}')
    if (typeof kept !== 'object' || kept === null) return {}
    return Object.fromEntries(Object.entries(kept).filter((entry): entry is [string, Kept] => {
      const one = entry[1] as Partial<Kept> | null
      return isLook(one?.seen) && (one.before === null || isLook(one.before))
    }))
  } catch {
    return {}
  }
}

/** The look this visit tells the changes from; null on a first visit, which has nothing to tell. */
export function lookBefore(projectId: string, now = Date.now()): Look | null {
  const kept = read()[projectId]
  if (kept === undefined) return null
  return now - kept.seen.at < VISIT ? kept.before : kept.seen
}

/** What was last seen of every project, the latest first. */
export function looks(): [projectId: string, seen: Look][] {
  return Object.entries(read()).map(([id, kept]): [string, Look] => [id, kept.seen]).sort((a, b) => b[1].at - a[1].at).slice(0, ASKED)
}

/** The person has seen all of `recent` that is this project's. A project that is gone is forgotten. */
export function sawProject(projectId: string, recent: Recent, now = Date.now()): void {
  const kept = read()
  const known = new Set(recent.projects.map(project => project.project_id))
  const mine = kept[projectId]
  const next = Object.fromEntries(Object.entries(kept).filter(([id]) => known.has(id)))
  next[projectId] = { seen: { upto: recent.upto, at: now }, before: mine === undefined ? null : now - mine.seen.at < VISIT ? mine.before : mine.seen }
  try {
    window.localStorage.setItem(KEY, JSON.stringify(next))
  } catch {
    // Without storage every visit is a first one.
  }
}

/** The looks as the reading takes them. */
export const sinceOf = (seen: readonly (readonly [projectId: string, look: Look])[]): string =>
  seen.map(([id, { upto }]) => `${id}@${upto}`).sort().join(',')
