// One job: the permissions that are not asked about again, read and taken back.
import { queryOptions } from '@tanstack/react-query'
import type { components } from './schema'
import { client, unwrap, unwrapEmpty } from './transport'

export type StandingPermission = components['schemas']['StandingPermission']
/** A folder whose permissions could not be read, so none of its own are in the list. */
export type UnreadPermissions = components['schemas']['UnreadPermissions']

export const standingPermissionsQuery = queryOptions({
  queryKey: ['standing-permissions'],
  queryFn: () => unwrap(client.GET('/api/harnesses/permissions')),
  retry: false,
  // One that was withdrawn while its session worked is gone once that work ends.
  refetchInterval: query => query.state.data?.permissions.some(one => one.withdraw === 'ending') ? 5000 : false,
})

export function withdrawPermission(id: string, commandId: string): Promise<void> {
  return unwrapEmpty(client.DELETE('/api/harnesses/permissions/{id}', {
    params: { path: { id }, query: { command_id: commandId } },
  }))
}
