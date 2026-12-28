import { queryOptions, type QueryClient } from '@tanstack/react-query'
import { writeSaved } from './saved-answer'
import type { components } from './schema'
import { client, unwrap } from './transport'

type Schemas = components['schemas']
export type AddOn = Schemas['AddOn']
export type AddOnRole = Schemas['AddOnRole']
type ProjectAddOns = Schemas['ProjectAddOns']

export function addOnsQuery(projectId: string) {
  return queryOptions({
    queryKey: ['project-add-ons', projectId],
    // Installing a program happens outside: coming back to the page looks again.
    refetchOnWindowFocus: 'always' as const,
    queryFn: ({ signal }) => unwrap(client.GET('/api/projects/{id}/add-ons', { params: { path: { id: projectId } }, signal })),
  })
}

export function setAddOn(projectId: string, addOn: string, commandId: string, roles: AddOnRole[], settings: Record<string, boolean>) {
  return unwrap(client.PUT('/api/projects/{id}/add-ons/{add_on}', {
    params: { path: { id: projectId, add_on: addOn } }, body: { command_id: commandId, roles, settings },
  }))
}

export function saveAddOnAnswer(cache: QueryClient, projectId: string, saved: AddOn) {
  return writeSaved<ProjectAddOns>(cache, addOnsQuery(projectId).queryKey, current =>
    current ? { ...current, add_ons: current.add_ons.map(item => item.id === saved.id ? saved : item) } : current)
}
