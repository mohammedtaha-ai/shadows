// One job: the messages people and agents wrote that hold some words, across every conversation.
import { infiniteQueryOptions } from '@tanstack/react-query'
import type { components } from './schema'
import { client, unwrap } from './transport'

export type SaidHit = components['schemas']['SaidHit']

/** Core reads the newest conversations for a moment and says where to go on: each page is one such read,
 * and a question nobody waits for any more ends there. Asked again each time, for messages come. */
export function saidQuery(words: string) {
  return infiniteQueryOptions({
    queryKey: ['conversations', 'said', words],
    initialPageParam: undefined as string | undefined,
    queryFn: ({ pageParam, signal }) => unwrap(client.GET('/api/conversations/said', { params: { query: { words, from: pageParam } }, signal })),
    getNextPageParam: page => page.next ?? undefined,
    gcTime: 0,
  })
}
