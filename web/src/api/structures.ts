// The structure library and a project's use of it, from HTTP call to cache.
// The types below are written by hand from docs/backend/specs/2026-12-24-project-structures-design.md;
// they are replaced by the served ones once Core publishes its routes.
import { queryOptions } from '@tanstack/react-query'
import type { components } from './schema'
import { client, unwrap } from './transport'
import { getParts } from './design'

type Schemas = components['schemas']
export type PartKind = Schemas['PartKind']
export type LayerSpec = Schemas['LayerSpec']
export type LayerRef = Schemas['LayerRef']
export type StructureRule = Schemas['StandardRule']
export interface StructureContent { parts: PartKind[]; rules: StructureRule[] }

export interface StructureSummary {
  id: string; name: string; about: string; shipped: boolean; latest: number
  parts: number; layers: number
  used_by: { project_id: string; name: string; number: number }[]
  archived: boolean
}
export interface Structure {
  id: string; name: string; about: string; shipped: boolean
  versions: { number: number; note: string; created_at: string }[]
  number: number; content: StructureContent
}
export type Enforce = 'refuse' | 'warn'
export interface ProjectStructure {
  structure: { id: string; name: string }; number: number; latest: number
  newer?: { number: number; changes: string[] } | null
  enforce: Enforce
  violations: { count: number; checked_at: string | null }
}
export interface LayerPlace { part: string; layer: string }
export interface Violation {
  path: string; line: number; imports: string; from: LayerPlace; to: LayerPlace
  allowed: string[]; exception?: unknown
}
export interface StructureException {
  id: string; path: string; to_layer: string; reason: string
  state: 'asked' | 'granted'; asked_by: string; created_at: string
}
export interface StructureProposal {
  id: string; name: string; about: string; content: StructureContent
  breaks: Violation[]
  status: 'Pending' | 'Approved' | 'Declined' | 'Superseded'
}

// Until the routes are in the served schema, the typed client does not know them.
type Loose = (path: string, init?: object) => Promise<{ data?: unknown; error?: unknown; response: Response }>
function call<T>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', path: string, init?: object): Promise<T> {
  const send = (client as unknown as Record<string, Loose>)[method]
  // The generated deadlines do not list these routes yet either, so they are sent directly.
  return unwrap(send(path, { ...init, fetch: (request: Request) => fetch(request) }) as Promise<{ data?: T; error?: unknown; response: Response }>) as Promise<T>
}
const at = (id: string, extra: object = {}) => ({ params: { path: { id, ...extra } } })

export const structureKeys = {
  all: ['structures'],
  list: ['structures', 'list'],
  one: (id: string, number?: number) => ['structures', 'one', id, number ?? 'latest'],
  // Under the design keys, so the project's events refetch these too.
  project: (projectId: string) => ['projects', projectId, 'design', 'structure'],
}

export const structuresQuery = queryOptions({
  queryKey: structureKeys.list,
  queryFn: () => call<StructureSummary[]>('GET', '/api/structures'),
})
export function structureQuery(id: string, number?: number) {
  return queryOptions({
    queryKey: structureKeys.one(id, number),
    queryFn: () => call<Structure>('GET', '/api/structures/{id}', { params: { path: { id }, query: { number } } }),
  })
}
export function createStructure(body: {
  command_id: string; name: string; about: string; content: StructureContent; from?: { id: string; number: number }
}) {
  return call<Structure>('POST', '/api/structures', { body })
}
export function saveStructureVersion(id: string, body: {
  command_id: string; expected_latest: number; note: string; content: StructureContent
}) {
  return call<Structure>('POST', '/api/structures/{id}/versions', { ...at(id), body })
}
export function changeStructure(id: string, body: { command_id: string; name?: string; about?: string; archived?: boolean }) {
  return call<unknown>('PUT', '/api/structures/{id}', { ...at(id), body })
}
export function importStructure(body: { command_id: string; yaml: string }) {
  return call<Structure>('POST', '/api/structures/import', { body })
}
export function exportStructure(id: string, number?: number) {
  return call<string>('GET', '/api/structures/{id}/export', { params: { path: { id }, query: { number } }, parseAs: 'text' })
}

export function projectStructureQuery(projectId: string) {
  return queryOptions({
    queryKey: structureKeys.project(projectId),
    queryFn: () => call<ProjectStructure>('GET', '/api/projects/{id}/structure', at(projectId)),
  })
}
export function setProjectStructure(projectId: string, body: {
  command_id: string; structure_id: string; number: number; enforce: Enforce
}) {
  return call<unknown>('PUT', '/api/projects/{id}/structure', { ...at(projectId), body })
}
export function violationsQuery(projectId: string) {
  return queryOptions({
    queryKey: [...structureKeys.project(projectId), 'violations'],
    queryFn: () => call<Violation[]>('GET', '/api/projects/{id}/structure/violations', at(projectId)),
  })
}
export function exceptionsQuery(projectId: string) {
  return queryOptions({
    queryKey: [...structureKeys.project(projectId), 'exceptions'],
    queryFn: () => call<StructureException[]>('GET', '/api/projects/{id}/structure/exceptions', at(projectId)),
  })
}
export function allowException(projectId: string, body: { command_id: string; path: string; to_layer: string; reason: string }) {
  return call<unknown>('POST', '/api/projects/{id}/structure/exceptions', { ...at(projectId), body })
}
export function answerException(projectId: string, x: string, body: { command_id: string; grant: boolean }) {
  return call<unknown>('POST', '/api/projects/{id}/structure/exceptions/{x}/answer', { ...at(projectId, { x }), body })
}
export function withdrawException(projectId: string, x: string) {
  return call<unknown>('DELETE', '/api/projects/{id}/structure/exceptions/{x}', at(projectId, { x }))
}

export function structureProposalQuery(projectId: string, proposalId: string) {
  return queryOptions({
    queryKey: [...structureKeys.project(projectId), 'proposal', proposalId],
    queryFn: () => call<StructureProposal>('GET', '/api/projects/{id}/structure/proposals/{p}', at(projectId, { p: proposalId })),
  })
}
export function answerStructureProposal(projectId: string, p: string, answer: 'approve' | 'decline', command_id: string) {
  return call<unknown>('POST', `/api/projects/{id}/structure/proposals/{p}/${answer}`, { ...at(projectId, { p }), body: { command_id } })
}

/** The project's own folders on each layer, keyed `part kind/layer`, read from its map. */
export function placesQuery(projectId: string) {
  return queryOptions({
    queryKey: [...structureKeys.project(projectId), 'places'],
    queryFn: async () => {
      const places: Record<string, string[]> = {}
      const top = (await getParts(projectId)).items
      const below = await Promise.all(top.map(part => getParts(projectId, part.id)))
      for (const part of [...top, ...below.flatMap(page => page.items)]) {
        for (const layer of part.content.layers ?? []) {
          if (layer.not_used != null || !part.content.kind) continue
          const list = places[`${part.content.kind}/${layer.layer}`] ??= []
          if (!list.includes(layer.place)) list.push(layer.place)
        }
      }
      return places
    },
  })
}
