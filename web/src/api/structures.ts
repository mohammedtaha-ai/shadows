// One job: the structure a project follows, what of it does not fit, and the person's exceptions to it.
import { queryOptions, type QueryClient } from '@tanstack/react-query'
import { designKeys, type MapProposal } from './design'
import { retryLost } from './error'
import { writeSaved } from './saved-answer'
import { client, unwrap } from './transport'

export interface StructureName { id: string; name: string }

/** One thing the project has that a structure does not, or the reverse. */
export type Misfit =
  | { what: 'missing_kind'; kind: string }
  | { what: 'unknown_kind'; part_id: string; title: string; kind: string }
  | { what: 'unknown_layer' | 'missing_layer'; part_id: string; title: string; layer: string }
  | { what: 'unknown_rule'; part_id: string; title: string; rule: string }
  | { what: 'repeated_addition'; kind: string }
  | { what: 'added_rule'; rule: string; kind: string }
  | { what: 'unknown_exception'; exception_id: string; path: string; to_layer: string }

/** The last day it holds, or the words of what has to happen first. */
export type ExceptionEnd = { on: string } | { when: string }

export interface StructureException {
  id: string
  path: string
  /** `part.layer`. */
  to_layer: string
  reason: string
  granted_by: string
  ends: ExceptionEnd | null
  state: 'granted' | 'expired'
  created_at: string
}

export interface ProjectStructure {
  structure: StructureName
  number: number
  latest: number
  /** Null: the project is on the newest version. */
  newer: { number: number; changes: string[] } | null
  does_not_fit: Misfit[]
  exceptions: StructureException[]
}

/** A structure before it is chosen, held against this project. */
export interface StructureOption extends StructureName {
  about: string
  /** The version choosing it takes. */
  number: number
  parts: string[]
  does_not_fit: Misfit[]
}

// Until the document names the routes, their answers are typed here.
interface Init { params: { path: Record<string, string>; query?: Record<string, string> }; body?: unknown }
type Call = <T>(path: string, init: Init) => Promise<{ data?: T; error?: unknown; response: Response }>
const get = client.GET as unknown as Call
const put = client.PUT as unknown as Call
const post = client.POST as unknown as Call
const remove = client.DELETE as unknown as Call

// Under the design's key, so the event that refreshes a project's design refreshes these.
const structureKey = (projectId: string) => [...designKeys.all(projectId), 'structure']
const project = (id: string) => ({ path: { id } })

export function projectStructureQuery(projectId: string) {
  return queryOptions({
    queryKey: structureKey(projectId), retry: retryLost,
    queryFn: () => unwrap(get<ProjectStructure>('/api/projects/{id}/structure', { params: project(projectId) })),
  })
}

export function structureOptionsQuery(projectId: string) {
  return queryOptions({
    queryKey: [...designKeys.all(projectId), 'structure-options'], retry: retryLost,
    queryFn: () => unwrap(get<StructureOption[]>('/api/projects/{id}/structures', { params: project(projectId) })),
  })
}

export function chooseStructure(projectId: string, commandId: string, id: string, number: number): Promise<ProjectStructure> {
  return unwrap(put<ProjectStructure>('/api/projects/{id}/structure', {
    params: project(projectId), body: { command_id: commandId, structure_id: id, number },
  }))
}

export interface ExceptionAsk { path: string; to_layer: string; reason: string; ends: ExceptionEnd | null }

export function grantException(projectId: string, commandId: string, ask: ExceptionAsk): Promise<ProjectStructure> {
  return unwrap(post<ProjectStructure>('/api/projects/{id}/structure/exceptions', {
    params: project(projectId), body: { command_id: commandId, ...ask },
  }))
}

export function withdrawException(projectId: string, commandId: string, exception: string): Promise<ProjectStructure> {
  return unwrap(remove<ProjectStructure>('/api/projects/{id}/structure/exceptions/{exception}', {
    params: { path: { id: projectId, exception }, query: { command_id: commandId } },
  }))
}

/** Shows Core's answer, then reads again what else of the design it changes: the standards, the
 * waiting maps and what each structure would not fit. */
export async function saveStructureAnswer(client: QueryClient, projectId: string, answer: ProjectStructure): Promise<void> {
  await writeSaved<ProjectStructure>(client, structureKey(projectId), answer)
  void client.invalidateQueries({ queryKey: designKeys.all(projectId) })
}

/** The structure a map was written for; null on a card from before Shadows said it. */
export function structureOf(proposal: MapProposal): StructureName | null {
  return (proposal as MapProposal & { structure?: StructureName | null }).structure ?? null
}
