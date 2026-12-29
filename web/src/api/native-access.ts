import { tr } from '@/i18n'
import { queryOptions } from '@tanstack/react-query'
import type { components } from './schema'
import type { NativeCli } from './native-extensions'
import { providerKey } from './native-changes'
import { client, unwrap } from './transport'

export type NativeAccess = components['schemas']['NativeAccess']
export type NativeRule = components['schemas']['NativeRule']
export type NativeRole = components['schemas']['NativeRole']
export type SavedGrant = components['schemas']['SavedGrant']
export type AccessEdit = components['schemas']['AccessEdit']
export type AccessSaved = components['schemas']['AccessSaved']

export function nativeAccessQuery(projectId: string, cli: NativeCli) {
  return queryOptions({
    queryKey: [...providerKey(cli), 'access', projectId],
    queryFn: async ({ signal }): Promise<NativeAccess> => {
      const result = await unwrap(client.GET('/api/projects/{id}/native-access/{cli}', {
        params: { path: { id: projectId, cli } }, signal,
      }))
      if (result.project_id !== projectId || result.cli !== cli) throw new Error(tr('common.accessTargetChanged'))
      return result
    },
    retry: false,
  })
}

export function saveNativeAccess(projectId: string, cli: NativeCli, body: AccessEdit): Promise<AccessSaved> {
  return unwrap(client.PUT('/api/projects/{id}/native-access/{cli}', {
    params: { path: { id: projectId, cli } }, body,
  }))
}
