// The project as one graph: parts, plans, screens, tables and tasks, and the links between them.
// The types are written here while the daemon's document does not describe the route yet.
import { queryOptions } from '@tanstack/react-query'
import { retryLost } from './error'
import { projectStateKeys } from './project-state'
import { client, unwrap } from './transport'

export type GalaxyState = 'idea' | 'draft' | 'approved' | 'ready' | 'running' | 'waiting' | 'done' | 'gap'

export type GalaxyRef = {
  part_id?: string
  outcome_id?: string
  workflow_id?: string
  version?: number
  task?: number
  element_id?: string
}

export type GalaxyNode = {
  id: string
  /** `part`, `outcome`, `plan`, `task`, `screen`, `table`; a later Core may add more. */
  kind: string
  parent: string | null
  title: string
  state: GalaxyState
  progress: { done: number; total: number } | null
  ref: GalaxyRef
}

export type GalaxyLinkKind = 'needs' | 'serves' | 'leads_to' | 'references' | 'builds'

export type GalaxyLink = { from: string; to: string; kind: GalaxyLinkKind }

export type Galaxy = {
  project: { id: string; name: string }
  /** Siblings come in the order they were made, so a new one is drawn after the ones already there. */
  nodes: GalaxyNode[]
  links: GalaxyLink[]
  truncated: boolean
}

type Untyped = {
  GET(path: string, init: { params: { path: { id: string } } }): Promise<{ data?: Galaxy; error?: unknown; response: Response }>
}

export function galaxyQuery(projectId: string) {
  return queryOptions({
    // Under the project state's reads, so every event that changes the state refetches this too.
    queryKey: [...projectStateKeys.reads(projectId), 'galaxy'] as const,
    queryFn: () => unwrap((client as unknown as Untyped).GET('/api/projects/{id}/galaxy', { params: { path: { id: projectId } } })),
    retry: retryLost,
  })
}
