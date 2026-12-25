// One job: unsent words whose conversation was deleted from another place, or while this page was closed.

import { type QueryClient, useQueryClient } from '@tanstack/react-query'
import { useEffect } from 'react'
import { threadQuery } from '@/api/threads'
import { forgetThread, threadsWithWords } from '../kept-words'

let asked = false

/** Asks Core about each conversation this browser still keeps words for. An unread answer, or a
 * conversation this Core does not know, keeps them: only a deletion takes them away. */
async function forgetDeleted(client: QueryClient): Promise<void> {
  for (const threadId of threadsWithWords()) {
    const thread = await client.fetchQuery({ ...threadQuery(threadId), retry: false }).catch(() => null)
    if (thread?.removed_at != null) forgetThread(threadId)
  }
}

/** Once in a page's life, when a message box first shows. */
export function useForgetDeleted(): void {
  const client = useQueryClient()
  useEffect(() => {
    if (asked) return
    asked = true
    void forgetDeleted(client)
  }, [client])
}
