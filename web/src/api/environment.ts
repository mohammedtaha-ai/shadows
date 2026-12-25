import { queryOptions, type QueryClient } from '@tanstack/react-query'
import { writeSaved } from './saved-answer'
import type { components } from './schema'
import { client, unwrap, unwrapEmpty } from './transport'

type Schemas = components['schemas']
export type EnvironmentView = Schemas['EnvironmentView']
export type EnvironmentContent = Schemas['EnvironmentContent']
export type EnvironmentEvent = Schemas['EnvironmentEvent']
export type RunCommand = Schemas['RunCommand']
export type CommandKind = Schemas['CommandKind']
export type CommandLine = Schemas['CommandLine']
export type RunView = Schemas['RunView']

/** The setup script's id among the commands. */
export const SETUP = 'setup'

const path = (projectId: string) => ({ path: { id: projectId } })

export function environmentQuery(projectId: string) {
  return queryOptions({
    queryKey: ['project-environment', projectId],
    queryFn: ({ signal }) => unwrap(client.GET('/api/projects/{id}/environment', { params: path(projectId), signal })),
  })
}

export function invalidateEnvironment(cache: QueryClient, projectId: string) {
  return cache.invalidateQueries({ queryKey: environmentQuery(projectId).queryKey })
}

export function saveEnvironment(projectId: string, commandId: string, expectedRevision: number, content: EnvironmentContent) {
  return unwrap(client.PUT('/api/projects/{id}/environment', {
    params: path(projectId), body: { command_id: commandId, expected_revision: expectedRevision, content },
  }))
}

export function saveEnvironmentAnswer(cache: QueryClient, projectId: string, saved: EnvironmentView) {
  return writeSaved(cache, environmentQuery(projectId).queryKey, saved)
}

export function suggestEnvironment(projectId: string) {
  return unwrap(client.GET('/api/projects/{id}/environment/suggestion', { params: path(projectId) }))
}

export function writeEnvironmentFile(projectId: string) {
  return unwrap(client.POST('/api/projects/{id}/environment/file', { params: path(projectId) }))
}

export function setSecret(projectId: string, commandId: string, name: string, value: string) {
  return unwrap(client.PUT('/api/projects/{id}/environment/secrets/{name}', {
    params: { path: { id: projectId, name } }, body: { command_id: commandId, value },
  }))
}

export function removeSecret(projectId: string, commandId: string, name: string) {
  return unwrapEmpty(client.DELETE('/api/projects/{id}/environment/secrets/{name}', {
    params: { path: { id: projectId, name }, query: { command_id: commandId } },
  }))
}

/** `shown` is the digest of a waiting setup script the person was shown: another one is not run. */
export function startCommand(projectId: string, command: string, restart: boolean, shown?: string) {
  const body = { restart, ...(shown === undefined ? {} : { setup_digest: shown }) }
  return unwrap(client.POST('/api/projects/{id}/environment/runs/{command}', { params: { path: { id: projectId, command } }, body }))
}

export function stopCommand(projectId: string, command: string) {
  return unwrap(client.POST('/api/projects/{id}/environment/runs/{command}/stop', {
    params: { path: { id: projectId, command } },
  }))
}
