// One job: readings of how the projects stand, for tests to answer with.
import type {
  ProjectStanding, Standing, StandingPart, StandingPlace, StandingStopped, StandingUnsettled, StandingWaiting, StandingWorking,
} from '@/api/standing'

const nowhere: StandingPlace = {
  thread_id: null, group_id: null, workflow_id: null, version: null, task: null, attempt_id: null, request_id: null, item_id: null,
}
export const at = (place: Partial<StandingPlace>): StandingPlace => ({ ...nowhere, ...place })
export const task = (number: number, attempt = 'a1'): StandingPlace => at({ workflow_id: 'w1', version: 1, task: number, attempt_id: attempt, thread_id: 'e1' })
export const secondsAgo = (seconds: number): number => Math.floor(Date.now() / 1000) - seconds

export const waits = (kind: StandingWaiting['kind'], title: string, over: Partial<StandingWaiting> = {}): StandingWaiting => ({
  kind, title, agent: 'Planner', since: secondsAgo(600), blocks_agent: kind === 'question' || kind === 'permission', at: at({ thread_id: 't1' }), ...over,
})
export const stopped = (cause: StandingStopped['cause'], title: string, over: Partial<StandingStopped> = {}): StandingStopped => ({
  cause, title, agent: 'Executor', how: cause === 'restart' ? 'interrupted' : 'failed', reason: null, resets_at: null, ended_at: secondsAgo(600), at: task(1), ...over,
})
export const works = (title: string, over: Partial<StandingWorking> = {}): StandingWorking => ({
  title, agent: 'Executor', started_at: secondsAgo(600), last_sign_at: secondsAgo(5), doing: null, queued: 0, quiet: false, at: task(1), ...over,
})
export const open = (kind: StandingUnsettled['kind'], title: string, over: Partial<StandingUnsettled> = {}): StandingUnsettled => ({
  kind, title, agent: 'Executor', since: secondsAgo(600), at: task(1), ...over,
})

export const stands = (project: { id: string; name: string }, over: Partial<ProjectStanding> = {}): ProjectStanding => ({
  project_id: project.id, title: project.name, assistant: false, waiting: [], working: [], stopped: [], older_stopped: 0, unsettled: [], unread: [], ...over,
})
export const lost = (part: StandingPart) => ({ part, reason: 'database is locked' })
export const reading = (projects: ProjectStanding[] = [], over: Partial<Standing> = {}): Standing => ({ read_at: secondsAgo(0), projects, unread: [], ...over })
