// The structure library and a project's use of it, from HTTP call to cache.
import { queryOptions } from '@tanstack/react-query'
import type { components } from './schema'
import { client, unwrap } from './transport'
import { getParts } from './design'

type Schemas = components['schemas']
export type PartKind = Schemas['PartKind']
export type LayerSpec = Schemas['LayerSpec']
export type LayerRef = Schemas['LayerRef']
export type StructureRule = Schemas['StandardRule']
export type StructureContent = Schemas['StructureContent']
export type StructureSummary = Schemas['StructureSummary']
export type Structure = Schemas['Structure']
export type Enforce = Schemas['Enforce']
export type ProjectStructure = Schemas['ProjectStructureView']
export type Violation = Schemas['Violation']
export type StructureException = Schemas['StructureException']
export type StructureProposal = Schemas['StructureProposal']

const at = (id: string) => ({ params: { path: { id } } })
const exceptionAt = (id: string, x: string) => ({ params: { path: { id, x } } })

export const structureKeys = {
  all: ['structures'],
  list: ['structures', 'list'],
  one: (id: string, number?: number) => ['structures', 'one', id, number ?? 'latest'],
  // Under the design keys, so the project's events refetch these too.
  project: (projectId: string) => ['projects', projectId, 'design', 'structure'],
}

export const structuresQuery = queryOptions({
  queryKey: structureKeys.list,
  queryFn: () => unwrap(client.GET('/api/structures')),
})
export function structureQuery(id: string, number?: number) {
  return queryOptions({
    queryKey: structureKeys.one(id, number),
    queryFn: () => unwrap(client.GET('/api/structures/{id}', { params: { path: { id }, query: { number } } })),
  })
}
export function createStructure(body: {
  command_id: string; name: string; about: string; content: StructureContent; from?: { id: string; number: number }
}) {
  return unwrap(client.POST('/api/structures', { body }))
}
export function saveStructureVersion(id: string, body: {
  command_id: string; expected_latest: number; note: string; content: StructureContent
}) {
  return unwrap(client.POST('/api/structures/{id}/versions', { ...at(id), body }))
}
export function changeStructure(id: string, body: { command_id: string; name?: string; about?: string; archived?: boolean }) {
  return unwrap(client.PUT('/api/structures/{id}', { ...at(id), body }))
}
export function importStructure(body: { command_id: string; yaml: string }) {
  return unwrap(client.POST('/api/structures/import', { body }))
}
export function exportStructure(id: string, number?: number) {
  return unwrap(client.GET('/api/structures/{id}/export', { params: { path: { id }, query: { number } }, parseAs: 'text' }))
}

export function projectStructureQuery(projectId: string) {
  return queryOptions({
    queryKey: structureKeys.project(projectId),
    queryFn: () => unwrap(client.GET('/api/projects/{id}/structure', at(projectId))),
  })
}
export function setProjectStructure(projectId: string, body: {
  command_id: string; structure_id: string; number: number; enforce: Enforce
}) {
  return unwrap(client.PUT('/api/projects/{id}/structure', { ...at(projectId), body }))
}
export function violationsQuery(projectId: string) {
  return queryOptions({
    queryKey: [...structureKeys.project(projectId), 'violations'],
    queryFn: () => unwrap(client.GET('/api/projects/{id}/structure/violations', at(projectId))),
  })
}
export function exceptionsQuery(projectId: string) {
  return queryOptions({
    queryKey: [...structureKeys.project(projectId), 'exceptions'],
    queryFn: () => unwrap(client.GET('/api/projects/{id}/structure/exceptions', at(projectId))),
  })
}
export function allowException(projectId: string, body: { command_id: string; path: string; to_layer: string; reason: string }) {
  return unwrap(client.POST('/api/projects/{id}/structure/exceptions', { ...at(projectId), body }))
}
export function answerException(projectId: string, x: string, body: { command_id: string; grant: boolean }) {
  return unwrap(client.POST('/api/projects/{id}/structure/exceptions/{x}/answer', { ...exceptionAt(projectId, x), body }))
}
export function withdrawException(projectId: string, x: string) {
  return unwrap(client.DELETE('/api/projects/{id}/structure/exceptions/{x}', exceptionAt(projectId, x)))
}

export function structureProposalQuery(projectId: string, proposalId: string) {
  return queryOptions({
    queryKey: [...structureKeys.project(projectId), 'proposal', proposalId],
    queryFn: () => unwrap(client.GET('/api/projects/{id}/structure/proposals/{proposal_id}', { params: { path: { id: projectId, proposal_id: proposalId } } })),
  })
}
export function answerStructureProposal(projectId: string, proposalId: string, answer: 'approve' | 'decline', command_id: string) {
  const init = { params: { path: { id: projectId, proposal_id: proposalId } }, body: { command_id } }
  return unwrap(answer === 'approve'
    ? client.POST('/api/projects/{id}/structure/proposals/{proposal_id}/approve', init)
    : client.POST('/api/projects/{id}/structure/proposals/{proposal_id}/decline', init))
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
