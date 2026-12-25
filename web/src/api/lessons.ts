// One job: what a project's stopped tasks taught it, with the person's word on each.
import { queryOptions, type QueryClient } from '@tanstack/react-query'
import { retryLost } from './error'
import type { components } from './schema'
import { client, unwrap, unwrapEmpty } from './transport'

/** One for a task in all versions of its plan. `files_changed` null: Git did not say. */
export type Lesson = components['schemas']['Lesson']

const lessonsKey = (projectId: string) => ['lessons', projectId] as const

export function lessonsQuery(projectId: string) {
  return queryOptions({
    queryKey: lessonsKey(projectId), retry: retryLost,
    queryFn: () => unwrap(client.GET('/api/projects/{id}/lessons', { params: { path: { id: projectId } } })),
  })
}

/** The person's words stand in place of the Planner's, for later stops of the task too. */
export function correctLesson(projectId: string, taskId: string, words: string, commandId: string): Promise<Lesson> {
  return unwrap(client.PUT('/api/projects/{id}/lessons/{task}', {
    params: { path: { id: projectId, task: taskId } }, body: { command_id: commandId, words },
  }))
}

/** For good: no later stop of the task leaves another. */
export function removeLesson(projectId: string, taskId: string, commandId: string): Promise<void> {
  return unwrapEmpty(client.DELETE('/api/projects/{id}/lessons/{task}', {
    params: { path: { id: projectId, task: taskId }, query: { command_id: commandId } },
  }))
}

export function invalidateLessons(client: QueryClient, projectId: string): Promise<void> {
  return client.invalidateQueries({ queryKey: lessonsKey(projectId) })
}
