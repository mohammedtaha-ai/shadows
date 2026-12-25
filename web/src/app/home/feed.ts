// One job: turning the one reading of every project into the lists the pages draw.
import { useQueries, useQuery } from '@tanstack/react-query'
import { useMemo } from 'react'
import { projectsQuery, type Project } from '@/api/projects'
import { projectExecutionsQuery, type ProjectExecution } from '@/api/runs'
import {
  type ProjectStanding, type Standing, type StandingPart, type StandingPlace, type StandingStopped, type StandingUnsettled,
  type StandingWaiting, type StandingWorking, standingQuery,
} from '@/api/standing'

/** The projects a person works in; the hidden one behind AYLUL is not among them. */
export function useWorkProjects() {
  const query = useQuery(projectsQuery)
  return { ...query, projects: query.data?.filter(project => !project.assistant) }
}

/** The hidden project behind AYLUL's conversations is AYLUL to the person who talks to it. */
export const projectName = (project: ProjectStanding): string => project.assistant ? 'AYLUL' : project.title

export interface Placed<T> { readonly project: ProjectStanding; readonly item: T }

/** A part that could not be read, and where; no project means none of them. */
export interface Unread { readonly part: StandingPart; readonly projects: readonly ProjectStanding[] }

export interface Day {
  /** What holds an agent up first, then the oldest first. Its length is the one count of what waits. */
  readonly waiting: readonly Placed<StandingWaiting>[]
  /** The most serious cause first, then the newest. */
  readonly stopped: readonly Placed<StandingStopped>[]
  /** The quiet ones first, then the longest at work. */
  readonly working: readonly Placed<StandingWorking>[]
  readonly unsettled: readonly Placed<StandingUnsettled>[]
  /** Stopped too long ago to be listed. */
  readonly olderStopped: number
  readonly unread: readonly Unread[]
  /** Everything was read, and none of it needs a look. */
  readonly clear: boolean
}

/** What keeps every agent of an account from working comes before what stopped one of them. */
const SERIOUS: Record<StandingStopped['cause'], number> = { sign_in: 0, limit: 1, other: 2, no_commit: 3, restart: 4 }
/** A cause that only a newer Core knows counts as any other. */
const serious = (cause: StandingStopped['cause']) => SERIOUS[cause] ?? SERIOUS.other

/** `projectId` narrows the day to one project; what could not be read for any of them stays said. */
export function dayOf(standing: Standing, projectId?: string): Day {
  const projects = projectId === undefined ? standing.projects : standing.projects.filter(project => project.project_id === projectId)
  const all = <T>(list: (project: ProjectStanding) => readonly T[]): Placed<T>[] =>
    projects.flatMap(project => list(project).map(item => ({ project, item })))
  const waiting = all(project => project.waiting)
    .sort((a, b) => Number(b.item.blocks_agent) - Number(a.item.blocks_agent) || a.item.since - b.item.since)
  const stopped = all(project => project.stopped)
    .sort((a, b) => serious(a.item.cause) - serious(b.item.cause) || b.item.ended_at - a.item.ended_at)
  const working = all(project => project.working)
    .sort((a, b) => Number(b.item.quiet) - Number(a.item.quiet) || a.item.started_at - b.item.started_at)
  const unsettled = all(project => project.unsettled).sort((a, b) => a.item.since - b.item.since)
  const unread = standing.unread.map((lost): Unread => ({ part: lost.part, projects: [] }))
  for (const project of projects) {
    for (const { part } of project.unread) {
      const at = unread.findIndex(lost => lost.part === part)
      if (at < 0) unread.push({ part, projects: [project] })
      // A part nobody has is not said once more for each project.
      else if (unread[at]!.projects.length > 0) unread[at] = { part, projects: [...unread[at]!.projects, project] }
    }
  }
  return {
    waiting, stopped, working, unsettled, unread,
    olderStopped: projects.reduce((sum, project) => sum + project.older_stopped, 0),
    clear: unread.length === 0 && waiting.length === 0 && stopped.length === 0 && !working.some(({ item }) => item.quiet) &&
      // A commit waiting for its judge is on its way; one that failed a check, or no longer holds, is not.
      unsettled.every(({ item }) => item.kind === 'to_judge' || item.kind === 'outside_author'),
  }
}

/** The reading, and what it holds for a page: nothing until the first answer, then the last one that came. */
export function useStanding(projectId?: string) {
  const read = useQuery(standingQuery)
  const { data } = read
  const day = useMemo(() => data === undefined ? undefined : dayOf(data, projectId), [data, projectId])
  return { read, day }
}

/** What a heading over several things says when they stand differently: the first of these that holds. */
export type MarkState = 'needs' | 'stopped' | 'unread' | 'quiet' | 'working'

/** What one heading or row stands for. */
export type Marked = Pick<Day, 'waiting' | 'stopped' | 'working' | 'unread'>

/** The part of a day in the places `here` picks. What could not be read is not one conversation's to say. */
export function dayAt(day: Day, here: (at: StandingPlace, agent: string | null) => boolean): Marked {
  const at = ({ item }: { item: { at: StandingPlace; agent: string | null } }) => here(item.at, item.agent)
  return { waiting: day.waiting.filter(at), stopped: day.stopped.filter(at), working: day.working.filter(at), unread: [] }
}

const PROPOSALS: readonly StandingWaiting['kind'][] = ['vision', 'map', 'roadmap', 'decision']

/** Answered on its project's page of proposals, whatever conversation it came from. */
export const isProposal = (kind: string): boolean => (PROPOSALS as readonly string[]).includes(kind)

/** What that page holds: what is answered elsewhere is not counted on the way to it. */
export function proposalsOf(day: Day): Marked {
  return {
    waiting: day.waiting.filter(({ item }) => isProposal(item.kind)), stopped: [], working: [],
    unread: day.unread.filter(({ part }) => part === 'proposals'),
  }
}

export function markOf(day: Marked): MarkState | null {
  return day.waiting.length > 0 ? 'needs'
    : day.stopped.length > 0 ? 'stopped'
    : day.unread.length > 0 ? 'unread'
    : day.working.some(({ item }) => item.quiet) ? 'quiet'
    : day.working.length > 0 ? 'working' : null
}

/** One row's own name, the same in every reading while it stands. */
export function rowId(kind: string, at: StandingPlace): string {
  return [kind, at.item_id ?? at.request_id ?? at.attempt_id ?? '', at.workflow_id ?? '', at.version ?? '', at.task ?? '', at.thread_id ?? ''].join(':')
}

export interface FinishedRun { readonly project: Project; readonly run: ProjectExecution }

/** The newest ended run of each task that no list of the day already tells of, the latest first. */
export function useFinishedRuns(day: Day | undefined, projectId?: string) {
  const all = useWorkProjects().projects ?? []
  const projects = projectId === undefined ? all : all.filter(project => project.id === projectId)
  const reads = useQueries({ queries: projects.map(project => projectExecutionsQuery(project.id)) })
  const taskOf = (workflow: string | null, version: number | null, task: number | null) => `${workflow}:${version}:${task}`
  const told = new Set([...day?.waiting ?? [], ...day?.stopped ?? [], ...day?.working ?? [], ...day?.unsettled ?? []]
    .filter(({ item }) => item.at.task !== null)
    .map(({ item }) => taskOf(item.at.workflow_id, item.at.version, item.at.task)))
  const newest = new Map<string, FinishedRun>()
  projects.forEach((project, index) => {
    for (const run of reads[index]?.data ?? []) {
      const task = taskOf(run.workflow_id, run.version, run.task)
      const known = newest.get(task)
      if (known === undefined || run.started_at > known.run.started_at) newest.set(task, { project, run })
    }
  })
  const finished = [...newest].flatMap(([task, entry]) => told.has(task) || entry.run.state === 'running' ? [] : [entry])
    .sort((a, b) => (b.run.ended_at ?? '').localeCompare(a.run.ended_at ?? ''))
  return { reads, finished }
}
