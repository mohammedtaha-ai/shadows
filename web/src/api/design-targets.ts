import { queryOptions, type QueryClient } from '@tanstack/react-query'
import type { components, paths } from './schema'
import { client, unwrap } from './transport'
import { historyKey, refreshProjected, threadKeys, type History } from './threads'

export type ScreenScope = components['schemas']['ScreenScope']
export type Target = components['schemas']['DesignTarget']
export type TargetFilter = NonNullable<paths['/api/projects/{id}/design-targets']['get']['parameters']['query']>

export function designTargetsQuery(projectId: string, filters: TargetFilter = {}) {
  return queryOptions({
    queryKey: ['design-targets', projectId, filters],
    queryFn: () => unwrap(client.GET('/api/projects/{id}/design-targets', {
      params: { path: { id: projectId }, query: filters },
    })),
  })
}

export function setDesignTargets(threadId: string, commandId: string, expectedScopeRevision: number,
  targets: ScreenScope[], suggestionEntryId?: string) {
  return unwrap(client.PUT('/api/threads/{id}/design-targets', {
    params: { path: { id: threadId } },
    body: { command_id: commandId, expected_scope_revision: expectedScopeRevision,
      targets, suggestion_entry_id: suggestionEntryId },
  }))
}

/** A thread's suggestion cards whose status Core may have changed: the one named, else every
 * loaded card still pending. A thread read as one array is invalidated whole instead. */
async function refreshSuggestions(cache: QueryClient, thread: string, entryId?: string) {
  const held = cache.getQueryData<History>(historyKey(thread))
  if (held === undefined) return cache.invalidateQueries({ queryKey: threadKeys.entries(thread) })
  const ids = entryId !== undefined
    ? held.items.filter(entry => entry.id === entryId).map(entry => entry.id)
    : held.items.filter(entry => entry.kind === 'DesignTargetSuggestion' && entry.card?.status === 'pending').map(entry => entry.id)
  // A read that fails leaves the card as it was; the next event or reconnect reads it again.
  await refreshProjected(cache, thread, ids).catch(() => {})
}

export async function refreshDesignScope(cache: QueryClient, project: string, thread?: string, entryId?: string) {
  const keys: readonly (readonly unknown[])[] = [
    ['design-targets', project], ['projects', project, 'conversation-roles'],
    ...(thread ? [threadKeys.list(project), threadKeys.detail(thread)] : []),
  ]
  await Promise.all([
    ...keys.map(queryKey => cache.invalidateQueries({ queryKey })),
    ...(thread ? [refreshSuggestions(cache, thread, entryId)] : []),
  ])
}

export function dismissSuggestion(threadId: string, entryId: string, commandId: string) {
  return unwrap(client.POST('/api/threads/{id}/design-target-suggestions/{entry_id}/dismiss', {
    params: { path: { id: threadId, entry_id: entryId } }, body: { command_id: commandId },
  }))
}
