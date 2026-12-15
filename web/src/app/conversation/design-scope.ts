import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { createContext, useRef } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import { refreshDesignScope, setDesignTargets, type ScreenScope } from '@/api/design-targets'
import { queuedQuery } from '@/api/threads'
import { anchorWriteKey } from './carried-send'

export const DesignerRunning = createContext(true)

export function useScopeBusy(threadId: string | undefined, running: boolean) {
  const sending = useIsMutating({ mutationKey: anchorWriteKey(threadId ?? null), exact: true })
  const queue = useQuery({ ...queuedQuery(threadId ?? ''), enabled: !!threadId })
  return running || sending > 0 || (!!threadId && queue.data?.length !== 0)
}

export function useScopeWrite(projectId: string, threadId?: string) {
  const cache = useQueryClient()
  const attempt = useRef<Attempt | null>(null)
  return useMutation({
    mutationFn: ({ revision, targets, suggestion }: { revision: number; targets: ScreenScope[]; suggestion?: string }) => {
      if (!threadId) throw new Error('Missing designer conversation')
      attempt.current = attemptFor(attempt.current, { threadId, revision, targets, suggestion })
      return setDesignTargets(threadId, attempt.current.commandId, revision, targets, suggestion)
    },
    onSettled: () => refreshDesignScope(cache, projectId, threadId),
  })
}
