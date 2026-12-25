// One job: how far each project has come and what came since the person last looked, as Core reads it.
import { queryOptions, type QueryClient } from '@tanstack/react-query'
import { askAgain } from './ask-again'
import type { StandsOver } from './runs'
import type { StandingPlace } from './standing'
import { client, unwrap } from './transport'

/** Every project at one moment. All times are in Unix seconds. */
export interface Recent {
  read_at: number
  /** The newest recorded event this answer knows of: what the next look begins after. */
  upto: number
  projects: ProjectRecent[]
  /** What could not be read for any project. */
  unread: UnreadRecent[]
}

export interface ProjectRecent {
  project_id: string
  /** When somebody last worked here; null when nobody did, or when `unread` says it was not read. */
  last_at: number | null
  plans: { approved: number; draft: number } | null
  /** The tasks of the approved versions work goes by. */
  tasks: { total: number; done: number; started: number; not_started: number } | null
  /** Null for a project whose last look was not named. */
  changes: { items: RecentChange[]; more: number } | null
  unread: UnreadRecent[]
}

/** Something that happened and still is so. */
export interface RecentChange {
  kind: 'task_done' | 'task_stopped' | 'plan_approved' | 'decision_accepted' | 'question_asked'
  title: string
  when: number
  /** What a done task's mark stands over; null for every other kind. */
  stands_over: StandsOver | null
  at: StandingPlace
}

export type RecentPart = 'activity' | 'turns' | 'plans' | 'tasks' | 'questions' | 'decisions'

/** A part that is missing, not empty. */
export interface UnreadRecent { part: RecentPart; reason: string }

const recentKey = ['recent'] as const

// Until the document names the route, its answer is typed here.
const get = client.GET as unknown as (path: '/api/recent', init?: { params: { query: { since: string } } }) =>
  Promise<{ data?: Recent; error?: unknown; response: Response }>

/** `since` names the projects whose changes are asked for and where the last look at each ended:
 * `<project id>@<upto>`, with commas between them. */
export const recentQuery = (since: string) => queryOptions({
  queryKey: [...recentKey, since],
  queryFn: () => unwrap(get('/api/recent', since === '' ? undefined : { params: { query: { since } } })),
})

export const invalidateRecent = (client: QueryClient): Promise<void> => askAgain(client, recentKey)
