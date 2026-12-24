// Who runs on what: the model each role starts on, in general and in one project.
import { queryOptions, type QueryClient } from '@tanstack/react-query'
import type { components } from './schema'
import { client, unwrap } from './transport'

export type Role = components['schemas']['Role']
export type RoleModel = components['schemas']['RoleModel']
export type RoleModels = components['schemas']['RoleModels']
export type RoleModelsAnswer = components['schemas']['RoleModelsAnswer']

const all = ['role-models'] as const

export function roleModelsQuery(projectId: string | null) {
  return queryOptions({
    queryKey: [...all, projectId],
    queryFn: () => unwrap(client.GET('/api/role-models', { params: { query: projectId === null ? {} : { project_id: projectId } } })),
  })
}

/** Saves one role's model, or clears it with `null`. The same id with the same body answers the first result. */
export function setRoleModel(role: Role, commandId: string, projectId: string | null, choice: RoleModel | null): Promise<RoleModelsAnswer> {
  return unwrap(client.PUT('/api/role-models/{role}', {
    params: { path: { role } }, body: { command_id: commandId, project_id: projectId, choice },
  }))
}

/** The general choice shows in every project, so each project's answer is read again. */
export async function saveRoleModelsAnswer(queryClient: QueryClient, projectId: string | null, answer: RoleModelsAnswer) {
  queryClient.setQueryData(roleModelsQuery(projectId).queryKey, answer)
  await queryClient.invalidateQueries({ queryKey: all })
}

/** What `role` starts on: the project's own choice, or the general one. */
export function roleModelOf(answer: RoleModelsAnswer | undefined, role: Role): RoleModel | null {
  return answer?.project?.[role] ?? answer?.general[role] ?? null
}
