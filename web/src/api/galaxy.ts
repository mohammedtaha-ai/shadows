// The project as one graph: parts, plans, screens, tables and tasks, and the links between them.
import { queryOptions } from '@tanstack/react-query'
import { retryLost } from './error'
import { projectStateKeys } from './project-state'
import type { components } from './schema'
import { client, unwrap } from './transport'

type Schemas = components['schemas']
export type Galaxy = Schemas['Galaxy']
export type GalaxyNode = Schemas['GalaxyNode']
export type GalaxyLink = Schemas['GalaxyLink']
export type GalaxyRef = Schemas['GalaxyRef']
export type GalaxyState = GalaxyNode['state']
export type GalaxyLinkKind = GalaxyLink['kind']

export function galaxyQuery(projectId: string) {
  return queryOptions({
    // Under the project state's reads, so every event that changes the state refetches this too.
    queryKey: [...projectStateKeys.reads(projectId), 'galaxy'] as const,
    queryFn: () => unwrap(client.GET('/api/projects/{id}/galaxy', { params: { path: { id: projectId } } })),
    retry: retryLost,
  })
}
