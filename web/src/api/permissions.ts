import { queryOptions, type QueryClient } from '@tanstack/react-query'
import { client, unwrap } from './transport'
import type { components } from './schema'

/** What a program told of the action beside its title; a thing it did not send is absent. */
export type PermissionDetails = components['schemas']['PermissionDetails']
export type WaitingPermission = components['schemas']['WaitingPermission']
type PermissionAnswer = components['schemas']['PermissionAnswer']
const permissionKeys = { waiting: () => ['aylul-permissions'] }
export const waitingPermissionsQuery = queryOptions({
  queryKey: permissionKeys.waiting(), retry: false,
  queryFn: () => unwrap(client.GET('/api/aylul/permissions')),
})
export function answerPermission(threadId: string, requestId: string, optionId: string, commandId: string): Promise<PermissionAnswer> {
  return unwrap(client.POST('/api/threads/{id}/session/permissions/{request_id}', {
    params: { path: { id: threadId, request_id: requestId } },
    body: { command_id: commandId, option_id: optionId },
  }))
}
export function invalidatePermissions(client: QueryClient) {
  return client.invalidateQueries({ queryKey: permissionKeys.waiting() })
}
