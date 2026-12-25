// One job: stopping one thing that works by the route of its kind, and telling how it ended.
import type { QueryClient } from '@tanstack/react-query'
import { ApiError } from '@/api/error'
import { projectExecutionsQuery, stopAttempt } from '@/api/runs'
import type { StandingWorking } from '@/api/standing'
import { listOperations, type Operation, stopTurn } from '@/api/threads'
import type { Placed } from '@/app/home'

/** `open` was asked to stop and has not ended yet. */
export type Outcome = 'stopped' | 'ended' | 'open'

const isOpen = ({ status_kind }: Operation) => status_kind === 'Pending' || status_kind === 'Running'
const seconds = (instant: string | null | undefined) => instant == null ? null : Math.floor(Date.parse(instant) / 1000)

export async function stopOne(client: QueryClient, { project, item }: Placed<StandingWorking>): Promise<Outcome> {
  const { attempt_id: attempt, thread_id: thread } = item.at
  if (attempt !== null) {
    const attempts = await client.fetchQuery({ ...projectExecutionsQuery(project.project_id), staleTime: 0 })
    if (attempts.some(({ id, state }) => id === attempt && state === 'running')) {
      const { state } = await stopAttempt(attempt)
      return state === 'stopped' ? 'stopped' : state === 'running' ? 'open' : 'ended'
    }
    // It committed and answers a question now. The attempt's own stop would close what its judge still needs.
  }
  if (thread === null) return 'ended'
  const turn = (await listOperations(thread)).find(isOpen)
  // The conversation may have gone on to a turn that nobody was shown.
  const listed = turn !== undefined && (attempt !== null || [turn.started_at, turn.created_at].some(at => seconds(at) === item.started_at))
  return listed ? stopListed(thread, turn) : 'ended'
}

/** Core answers a stop once the agent let go; the turn's ending may still be on its way to the record. */
async function stopListed(thread: string, turn: Operation): Promise<Outcome> {
  let now: Operation
  try {
    now = await stopTurn(turn.id)
  } catch (error) {
    if (error instanceof ApiError && error.problem.kind === 'daemon' && error.problem.status === 409) return 'ended'
    throw error
  }
  for (let tries = 0; isOpen(now) && tries < 10; tries++) {
    await new Promise(resolve => setTimeout(resolve, 500))
    now = (await listOperations(thread)).find(({ id }) => id === turn.id) ?? now
  }
  return isOpen(now) ? 'open' : now.status_kind === 'Cancelled' ? 'stopped' : 'ended'
}
