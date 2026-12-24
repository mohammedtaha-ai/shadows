// One job: what every project has for the person right now, read once for the day's page and the sidebar.
import { useQueries, useQuery, type UseQueryResult } from '@tanstack/react-query'
import { waitingQuery, type WaitingItem } from '@/api/design'
import { waitingPermissionsQuery, type WaitingPermission } from '@/api/permissions'
import { projectsQuery, type Project } from '@/api/projects'
import { projectExecutionsQuery, type ProjectExecution } from '@/api/runs'

/** The projects a person works in; the hidden one behind AYLUL is not among them. */
export function useWorkProjects() {
  const query = useQuery(projectsQuery)
  return { ...query, projects: query.data?.filter(project => !project.assistant) }
}

export interface InProject<T> { readonly project: Project; readonly item: T }

/** How far several reads have come. Whatever they hold is shown as it arrives, but only
 * `known` says that nothing is missing: an empty list before that proves nothing. */
export interface Reading {
  readonly pending: boolean
  /** Why a part could not be read; the first of them. */
  readonly error: Error | null
  readonly known: boolean
  /** Reads the failed parts again, and only those. */
  readonly retry: () => void
}

type Read = Pick<UseQueryResult, 'isPending' | 'error' | 'refetch'>

function readingOf(reads: readonly Read[]): Reading {
  const failed = reads.filter(read => read.error !== null)
  const pending = reads.some(read => read.isPending)
  return {
    pending,
    error: failed[0]?.error ?? null,
    known: !pending && failed.length === 0,
    retry: () => { for (const read of failed) void read.refetch({ cancelRefetch: false }) },
  }
}

export interface Needs extends Reading {
  /** Requests a live session holds until the person answers, in any project and in AYLUL's own. */
  readonly permissions: readonly WaitingPermission[]
  /** Proposals and decisions waiting for the person, project by project. */
  readonly items: readonly InProject<WaitingItem>[]
  /** The one count of what waits, the same wherever it is shown. */
  readonly count: number
}

/** Everything that waits for the person. */
export function useNeeds(): Needs {
  const query = useWorkProjects()
  const permissions = useQuery(waitingPermissionsQuery)
  const queues = useQueries({ queries: query.projects?.map(project => waitingQuery(project.id)) ?? [] })
  const asked = permissions.data ?? []
  const items = query.projects?.flatMap((project, index): InProject<WaitingItem>[] => queues[index]?.data?.items.map(item => ({ project, item })) ?? []) ?? []
  return { ...readingOf([permissions, query, ...queues]), permissions: asked, items, count: asked.length + items.length }
}

/** Every project's recorded executor runs. */
export function useExecutions() {
  const query = useWorkProjects()
  const runs = useQueries({ queries: query.projects?.map(project => projectExecutionsQuery(project.id)) ?? [] })
  const items = query.projects?.flatMap((project, index): InProject<ProjectExecution>[] => runs[index]?.data?.map(item => ({ project, item })) ?? []) ?? []
  return {
    ...readingOf([query, ...runs]),
    running: items.filter(({ item }) => item.state === 'running'),
    ended: items.filter(({ item }) => item.state !== 'running')
      .sort((a, b) => (b.item.ended_at ?? '').localeCompare(a.item.ended_at ?? '')),
  }
}
