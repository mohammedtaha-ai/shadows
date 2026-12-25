// Taking in a project whose code Shadows did not build: whether it was read, the readers, the
// report and the person's choice.
import { queryOptions } from '@tanstack/react-query'
import type { components } from './schema'
import { client, unwrap } from './transport'

type Schemas = components['schemas']
export type Intake = Schemas['IntakeView']
export type IntakeArea = Schemas['IntakeArea']
export type IntakeChoice = Schemas['IntakeChoice']
export type IntakeReport = Schemas['IntakeReport']
export type IntakeNotice = Schemas['IntakeNotice']
export type StructureCandidate = Schemas['StructureCandidate']
export type ReaderChoice = Schemas['ReaderChoice']

const at = (id: string) => ({ params: { path: { id } } })

/** Under the design keys, so the project's events refetch it. */
export const intakeKey = (projectId: string) => ['projects', projectId, 'design', 'intake']

export function intakeQuery(projectId: string) {
  return queryOptions({
    queryKey: intakeKey(projectId),
    queryFn: () => unwrap(client.GET('/api/projects/{id}/intake', at(projectId))),
    // Listing the files announces nothing, so that one state is asked again.
    refetchInterval: query => (query.state.data?.state === 'indexing' ? 2_000 : false),
  })
}
export function startIntake(projectId: string, command_id: string, reader?: ReaderChoice) {
  return unwrap(client.POST('/api/projects/{id}/intake/start', { ...at(projectId), body: { command_id, reader } }))
}
export function stopIntake(projectId: string, command_id: string) {
  return unwrap(client.POST('/api/projects/{id}/intake/stop', { ...at(projectId), body: { command_id } }))
}
export function skipIntake(projectId: string, command_id: string) {
  return unwrap(client.POST('/api/projects/{id}/intake/skip', { ...at(projectId), body: { command_id } }))
}
export function chooseIntake(projectId: string, command_id: string, choice: IntakeChoice, structure?: string) {
  return unwrap(client.POST('/api/projects/{id}/intake/choice', { ...at(projectId), body: { command_id, choice, structure } }))
}
