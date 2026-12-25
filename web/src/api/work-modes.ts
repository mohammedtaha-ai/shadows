// One job: where a project's agents write, by the person's own settings and permissions.
import { queryOptions, type QueryClient } from '@tanstack/react-query'
import { retryLost } from './error'
import { writeSaved } from './saved-answer'
import type { components } from './schema'
import { client, unwrap } from './transport'

type Schemas = components['schemas']

/** The mode an attempt was started in, as its row keeps it. */
export type AttemptMode = Schemas['WorkMode']
/** The modes a person can choose as a setting. Writing in their own folder is never one of them. */
export type WorkMode = Exclude<AttemptMode, 'direct'>
/** Where that mode came from; null for an attempt from before it was recorded. */
export type ModeSource = Schemas['WorkModeSource']
/** The mode that counts, and why. */
export type EffectiveMode = Schemas['EffectiveWorkMode']
export type AgentRole = Schemas['AgentRole']
export type WorkPolicy = Schemas['WorkPolicy']
export type SavedPolicy = Schemas['SavedWorkPolicy']
/** Leave to write in the person's own folder, for one work. */
export type DirectGrant = Schemas['DirectGrant']
export type WorkModes = Schemas['WorkModes']

const modesKey = (projectId: string) => ['work-modes', projectId] as const
const project = (id: string) => ({ path: { id } })

export function workModesQuery(projectId: string) {
  return queryOptions({
    queryKey: modesKey(projectId), retry: retryLost,
    queryFn: () => unwrap(client.GET('/api/projects/{id}/work-modes', { params: project(projectId) })),
  })
}

/** `role` null is the project's own setting; `mode` null takes a setting away. */
export function setWorkMode(projectId: string, commandId: string, role: AgentRole | null, mode: WorkMode | null): Promise<WorkModes> {
  return unwrap(client.PUT('/api/projects/{id}/work-modes', { params: project(projectId), body: { command_id: commandId, role, mode } }))
}

export function setWorkPolicy(projectId: string, commandId: string, policy: WorkPolicy | null): Promise<WorkModes> {
  return unwrap(client.PUT('/api/projects/{id}/work-policy', { params: project(projectId), body: { command_id: commandId, policy } }))
}

/** The whole list each time. */
export function setWorkCopies(projectId: string, commandId: string, copies: string[]): Promise<WorkModes> {
  return unwrap(client.PUT('/api/projects/{id}/work-copies', { params: project(projectId), body: { command_id: commandId, copies } }))
}

export type DirectAsk = Omit<Schemas['GrantDirect'], 'command_id'>

export function grantDirect(projectId: string, commandId: string, ask: DirectAsk): Promise<DirectGrant> {
  return unwrap(client.POST('/api/projects/{id}/direct-grants', { params: project(projectId), body: { command_id: commandId, ...ask } }))
}

/** Withdrawn while its agent works, it stops the agent. */
export function withdrawDirect(grant: string, commandId: string): Promise<DirectGrant> {
  return unwrap(client.DELETE('/api/direct-grants/{grant}', { params: { path: { grant }, query: { command_id: commandId } } }))
}

export function saveModesAnswer(client: QueryClient, projectId: string, modes: WorkModes): Promise<void> {
  return writeSaved<WorkModes>(client, modesKey(projectId), modes)
}

export function invalidateWorkModes(client: QueryClient, projectId: string): Promise<void> {
  return client.invalidateQueries({ queryKey: modesKey(projectId) })
}
