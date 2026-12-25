// One job: the one reading of how every project stands, and asking for it again.
import { queryOptions, type QueryClient } from '@tanstack/react-query'
import { retryLost } from './error'
import { client, unwrap } from './transport'

/** Every project at one moment. All times are in Unix seconds. */
export interface Standing {
  read_at: number
  /** As the project list orders them. */
  projects: ProjectStanding[]
  /** What could not be read for any project. */
  unread: UnreadPart[]
}

export interface ProjectStanding {
  project_id: string
  title: string
  /** The project of AYLUL's conversations. */
  assistant: boolean
  waiting: StandingWaiting[]
  working: StandingWorking[]
  stopped: StandingStopped[]
  /** How many stopped more than 14 days ago; they are only counted. */
  older_stopped: number
  /** Work that ended and is not settled: never to be shown as finished. */
  unsettled: StandingUnsettled[]
  unread: UnreadPart[]
}

export type StandingPart = 'permissions' | 'questions' | 'proposals' | 'plans' | 'turns' | 'runs' | 'works'

/** A part whose rows are missing, not absent. */
export interface UnreadPart { part: StandingPart; reason: string }

export interface StandingWaiting {
  /** `result` is a finished work to accept, send back or reject. */
  kind: 'permission' | 'question' | 'vision' | 'map' | 'roadmap' | 'decision' | 'plan' | 'conflict' | 'handed_back' | 'result'
  title: string
  /** `Planner`, `Designer`, `Executor` or an AYLUL agent's slug; null for an external agent. */
  agent: string | null
  since: number
  /** An agent can do nothing more until it is answered. */
  blocks_agent: boolean
  /** What keeps a `result` out of the person's files; nothing where only their word does. */
  held?: { kind: string } | null
  at: StandingPlace
}

export interface StandingWorking {
  at: StandingPlace
  title: string
  agent: string
  started_at: number
  last_sign_at: number
  /** The title of the tool call that is open. */
  doing: string | null
  queued: number
  quiet: boolean
}

export interface StandingStopped {
  at: StandingPlace
  title: string
  agent: string
  how: 'failed' | 'interrupted'
  cause: 'sign_in' | 'limit' | 'restart' | 'no_commit' | 'other'
  /** The reason as it was recorded, for details. */
  reason: string | null
  /** When the account may work again, for `limit`. */
  resets_at: number | null
  ended_at: number
}

export interface StandingUnsettled {
  kind: 'to_judge' | 'checks_not_passed' | 'outside_author' | 'no_longer_holds'
  title: string
  agent: string | null
  since: number
  at: StandingPlace
}

/** Where a row is answered or opened; what does not apply is null. */
export interface StandingPlace {
  thread_id: string | null
  /** The group whose member's conversation it is: it is answered on the group's page. */
  group_id: string | null
  workflow_id: string | null
  version: number | null
  task: number | null
  attempt_id: string | null
  /** The work with a folder of its own. */
  work_id?: string | null
  request_id: string | null
  item_id: string | null
}

const standingKey = ['standing'] as const

// Until the document names the route, its answer is typed here.
const get = client.GET as unknown as (path: '/api/standing') => Promise<{ data?: Standing; error?: unknown; response: Response }>

/** Silence sends no event, and an agent goes quiet in silence: so it is read once a minute too, while
 * the page is visible. */
export const standingQuery = queryOptions({
  queryKey: standingKey,
  queryFn: () => unwrap(get('/api/standing')),
  // A hidden page holds its second try until it is shown again, and every later event would wait on it.
  retry: (failures, error) => document.visibilityState !== 'hidden' && retryLost(failures, error),
  refetchInterval: 60_000,
  refetchIntervalInBackground: false,
})

const asking = new WeakMap<QueryClient, { again: boolean }>()

/** Asks for the reading again. Each reading asks every part of Core, and ten projects can report at
 * once: what is announced while one runs is answered by one more after it, never by one each. */
export async function invalidateStanding(client: QueryClient): Promise<void> {
  const running = asking.get(client)
  if (running !== undefined) { running.again = true; return }
  const mine = { again: false }
  asking.set(client, mine)
  const read = () => client.invalidateQueries({ queryKey: standingKey }, { cancelRefetch: false })
  try {
    // One already under way may have passed the part that just changed: it ends first, then a new one.
    if (client.isFetching({ queryKey: standingKey }) > 0) await read()
    do {
      mine.again = false
      await read()
    } while (mine.again)
  } finally {
    asking.delete(client)
  }
}
