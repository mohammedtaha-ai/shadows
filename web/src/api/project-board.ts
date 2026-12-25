// One job: what stands between a project and its goal, as Core reads it, and asking for it again.
import { queryOptions, type QueryClient } from '@tanstack/react-query'
import { askAgain } from './ask-again'
import { retryLost } from './error'
import type { components } from './schema'
import { client, unwrap } from './transport'

export type ProjectBoard = components['schemas']['ProjectBoard']
export type BoardPart = components['schemas']['BoardPart']
export type BoardBlocker = components['schemas']['BoardBlocker']
export type BlockerKind = components['schemas']['BlockerKind']
export type BoardTask = components['schemas']['BoardTask']
export type BoardCheck = components['schemas']['BoardCheck']
export type OutcomeStates = components['schemas']['OutcomeStates']

const boardKey = (projectId: string) => ['projects', projectId, 'board'] as const

/** It compares files as they are now, and a file somebody edits sends no event: each visit asks. */
export function projectBoardQuery(projectId: string) {
  return queryOptions({
    queryKey: boardKey(projectId),
    queryFn: () => unwrap(client.GET('/api/projects/{id}/board', { params: { path: { id: projectId } } })),
    retry: retryLost,
    staleTime: 0,
    refetchOnMount: 'always',
  })
}

/** Its read asks Git for every done task, so what is announced while one runs waits for the next. */
export const invalidateProjectBoard = (client: QueryClient, projectId: string): Promise<void> => askAgain(client, boardKey(projectId))
