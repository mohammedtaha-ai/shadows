// One job: readings of how the projects stand, for tests to answer with.
import type { ProjectRecent, Recent, RecentChange } from '@/api/recent'
import type {
  ProjectStanding, Standing, StandingPart, StandingPlace, StandingStopped, StandingUnsettled, StandingWaiting, StandingWorking,
} from '@/api/standing'

const nowhere: StandingPlace = {
  thread_id: null, group_id: null, workflow_id: null, version: null, task: null, attempt_id: null, work_id: null, request_id: null, item_id: null,
}
export const at = (place: Partial<StandingPlace>): StandingPlace => ({ ...nowhere, ...place })
export const task = (number: number, attempt = 'a1'): StandingPlace => at({ workflow_id: 'w1', version: 1, task: number, attempt_id: attempt, thread_id: 'e1' })
export const secondsAgo = (seconds: number): number => Math.floor(Date.now() / 1000) - seconds

export const waits = (kind: StandingWaiting['kind'], title: string, over: Partial<StandingWaiting> = {}): StandingWaiting => ({
  kind, title, agent: 'Planner', since: secondsAgo(600), blocks_agent: kind === 'question' || kind === 'permission', held: null, at: at({ thread_id: 't1' }), ...over,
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

/** A project where nothing was planned yet, and nobody said when they last looked. */
export const came = (project: { id: string }, over: Partial<ProjectRecent> = {}): ProjectRecent => ({
  project_id: project.id, last_at: null, plans: { approved: 0, draft: 0 }, tasks: { total: 0, done: 0, started: 0, not_started: 0 }, changes: null, unread: [], ...over,
})
/** How far one approved plan's tasks are. */
export const tasks = (done: number, total: number, started = 0): Pick<ProjectRecent, 'plans' | 'tasks'> => ({
  plans: { approved: 1, draft: 0 }, tasks: { total, done, started, not_started: total - done - started },
})
export const change = (kind: RecentChange['kind'], title: string, over: Partial<RecentChange> = {}): RecentChange => ({
  kind, title, when: secondsAgo(600), stands_over: kind === 'task_done' ? 'passed' : null, at: task(1), ...over,
})
export const recently = (projects: ProjectRecent[] = [], over: Partial<Recent> = {}): Recent => ({ read_at: secondsAgo(0), upto: 100, projects, unread: [], ...over })
