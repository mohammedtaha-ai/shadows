// AYLUL configuration calls over the shared generated transport.
import { queryOptions } from '@tanstack/react-query'
import { client, unwrap, unwrapEmpty } from './transport'
import type { components } from './schema'

export type Provider = components['schemas']['Provider']
export type ProviderInput = components['schemas']['ProviderInput']
export type Agent = components['schemas']['Agent']
export type AgentInput = components['schemas']['AgentInput']
export type EnvEntry = components['schemas']['EnvEntry']
export type ProviderPreset = components['schemas']['ProviderPreset']
export type ProviderTestOutcome = components['schemas']['ProviderTestOutcome']
type ProviderTest = components['schemas']['ProviderTest']
type SavedProviderTest = components['schemas']['SavedProviderTest']

export const profileKeys = {
  presets: () => ['aylul-provider-presets'],
  providers: () => ['aylul-providers'],
  agents: () => ['aylul-agents'],
  template: () => ['aylul-agent-template'],
  threads: (slug: string) => ['aylul-agent', slug, 'threads'],
  env: (slug: string) => ['aylul-agent', slug, 'env'],
}

export const providerPresetsQuery = queryOptions({
  queryKey: profileKeys.presets(), staleTime: Infinity,
  queryFn: () => unwrap(client.GET('/api/aylul/provider-presets')),
})
export function testProvider(body: ProviderTest, signal: AbortSignal): Promise<ProviderTestOutcome> {
  return unwrap(client.POST('/api/aylul/providers/test', { body, signal }))
}
/** Tests the address the body names. Without `api_key`, Core uses the stored key, and only
 * when that address is the saved one. */
export function testSavedProvider(slug: string, body: SavedProviderTest, signal: AbortSignal): Promise<ProviderTestOutcome> {
  return unwrap(client.POST('/api/aylul/providers/{slug}/test', { params: { path: { slug } }, body, signal }))
}

export const providersQuery = queryOptions({
  queryKey: profileKeys.providers(), queryFn: () => unwrap(client.GET('/api/aylul/providers')),
})
export const agentsQuery = queryOptions({
  queryKey: profileKeys.agents(), queryFn: () => unwrap(client.GET('/api/aylul/agents')),
})
export const agentTemplateQuery = queryOptions({
  queryKey: profileKeys.template(), staleTime: Infinity,
  queryFn: () => unwrap(client.GET('/api/aylul/agent-template')),
})
export function agentThreadsQuery(slug: string) {
  return queryOptions({ queryKey: profileKeys.threads(slug),
    queryFn: () => unwrap(client.GET('/api/aylul/agents/{slug}/threads', {
      params: { path: { slug } },
    })) })
}
export function agentEnvQuery(slug: string) {
  return queryOptions({ queryKey: profileKeys.env(slug),
    queryFn: () => unwrap(client.GET('/api/aylul/agents/{slug}/env', {
      params: { path: { slug } },
    })) })
}
/** Saves the configuration, and `apiKey` when given, in one write. */
export function saveProvider(slug: string | null, commandId: string, input: ProviderInput, apiKey: string | null) {
  const body = { command_id: commandId, ...input, ...(apiKey !== null && { api_key: apiKey }) }
  return slug === null ? unwrap(client.POST('/api/aylul/providers', { body }))
    : unwrap(client.PUT('/api/aylul/providers/{slug}', { params: { path: { slug } }, body }))
}
export function deleteProvider(slug: string, commandId: string) {
  return unwrapEmpty(client.DELETE('/api/aylul/providers/{slug}', {
    params: { path: { slug }, query: { command_id: commandId } },
  }))
}
export function removeProviderKey(slug: string, commandId: string) {
  return unwrapEmpty(client.DELETE('/api/aylul/providers/{slug}/key', {
    params: { path: { slug }, query: { command_id: commandId } },
  }))
}
export function saveAgent(slug: string | null, commandId: string, input: AgentInput) {
  const body = { command_id: commandId, ...input }
  return slug === null ? unwrap(client.POST('/api/aylul/agents', { body }))
    : unwrap(client.PUT('/api/aylul/agents/{slug}', { params: { path: { slug } }, body }))
}
export function deleteAgent(slug: string, commandId: string) {
  return unwrapEmpty(client.DELETE('/api/aylul/agents/{slug}', {
    params: { path: { slug }, query: { command_id: commandId } },
  }))
}
export function setAgentEnv(slug: string, name: string, commandId: string, value: string) {
  return unwrap(client.PUT('/api/aylul/agents/{slug}/env/{name}', {
    params: { path: { slug, name } }, body: { command_id: commandId, value },
  }))
}
export function removeAgentEnv(slug: string, name: string, commandId: string) {
  return unwrapEmpty(client.DELETE('/api/aylul/agents/{slug}/env/{name}', {
    params: { path: { slug, name }, query: { command_id: commandId } },
  }))
}
