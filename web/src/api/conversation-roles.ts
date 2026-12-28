import { word } from '@/i18n'
import { queryOptions } from '@tanstack/react-query'
import { retryLost } from './error'
import type { components } from './schema'
import { client, unwrap } from './transport'

export type RoleCatalog = components['schemas']['RoleCatalog']
export type ProjectRole = components['schemas']['ProjectRole']

export function conversationRolesQuery(projectId: string, offerId?: string) {
  return queryOptions({
    queryKey: ['projects', projectId, 'conversation-roles', offerId ?? null],
    queryFn: () => unwrap(client.GET('/api/projects/{id}/conversation-roles', {
      params: {
        path: { id: projectId },
        query: offerId === undefined ? undefined : { offer_id: offerId },
      },
    })),
    retry: retryLost,
  })
}

export type RoleAppearance = {
  role: string
  label: string
  iconKey?: string
  tone?: string
}

/** Retain the saved ID for a historical role that the catalog no longer lists. */
export function roleAppearance(catalog: RoleCatalog | undefined, role: string, fallbackLabel = role): RoleAppearance {
  const metadata = catalog?.roles.find(entry => entry.id === role)
  return { role, label: word(metadata?.label ?? fallbackLabel), iconKey: metadata?.icon_key, tone: metadata?.tone }
}
