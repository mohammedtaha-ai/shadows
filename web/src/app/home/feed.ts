// One job: what every project has for the person right now, read once for Home, the rail and the sidebar.
import { useQueries, useQuery } from '@tanstack/react-query'
import { waitingQuery, type WaitingItem } from '@/api/design'
import { projectsQuery, type Project } from '@/api/projects'
import { projectExecutionsQuery, type ProjectExecution } from '@/api/runs'

/** The projects a person works in; the hidden one behind AYLUL is not among them. */
export function useWorkProjects() {
  const query = useQuery(projectsQuery)
  return { ...query, projects: query.data?.filter(project => !project.assistant) }
}

export interface InProject<T> { readonly project: Project; readonly item: T }

/** Every proposal and decision waiting for the person, project by project. */
export function useWaiting() {
  const { projects } = useWorkProjects()
  const queues = useQueries({ queries: projects?.map(project => waitingQuery(project.id)) ?? [] })
  return {
    items: projects?.flatMap((project, index): InProject<WaitingItem>[] => queues[index]?.data?.items.map(item => ({ project, item })) ?? []) ?? [],
    pending: projects === undefined || queues.some(queue => queue.isPending),
    error: queues.find(queue => queue.error !== null)?.error ?? null,
  }
}

export function useWaitingTotal(): number {
  return useWaiting().items.length
}

/** Every project's recorded executor runs. */
export function useExecutions() {
  const { projects } = useWorkProjects()
  const runs = useQueries({ queries: projects?.map(project => projectExecutionsQuery(project.id)) ?? [] })
  const items = projects?.flatMap((project, index): InProject<ProjectExecution>[] => runs[index]?.data?.map(item => ({ project, item })) ?? []) ?? []
  return {
    running: items.filter(({ item }) => item.state === 'running'),
    ended: items.filter(({ item }) => item.state !== 'running')
      .sort((a, b) => (b.item.ended_at ?? '').localeCompare(a.item.ended_at ?? '')),
    pending: projects === undefined || runs.some(run => run.isPending),
    error: runs.find(run => run.error !== null)?.error ?? null,
  }
}
