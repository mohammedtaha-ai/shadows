// One job: the two page reads over the generated client. The cache that merges
// their answers is entry-history.ts.
import type { components } from './schema'
import { client, unwrap } from './transport'

export type EntryPage = components['schemas']['EntryPage']
type ThreadEntry = components['schemas']['ThreadEntry']
export type WindowRequest = { limit?: number; before?: number; after?: number; around?: number }

/** Up to 200 entries in ascending ordinal from one read snapshot. */
export function readEntryPage(threadId: string, window: WindowRequest, signal: AbortSignal): Promise<EntryPage> {
  return unwrap(client.GET('/api/threads/{id}/entries/page', {
    params: { path: { id: threadId }, query: { limit: 200, ...window } }, signal,
  }))
}

/** One entry, projected as the array route projects it. */
export function readProjectedEntry(threadId: string, id: string, signal: AbortSignal): Promise<ThreadEntry> {
  return unwrap(client.GET('/api/threads/{id}/entries/{entry_id}', {
    params: { path: { id: threadId, entry_id: id } }, signal,
  }))
}
