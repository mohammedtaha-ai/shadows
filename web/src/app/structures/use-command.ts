// One job: a mutation that is safe to press again: the same request keeps its command id.
import { useMutation, useQueryClient, type QueryKey } from '@tanstack/react-query'
import { useRef } from 'react'
import { type Attempt, attemptFor } from '@/api/command-id'

export function useCommand<P extends object, R>(send: (commandId: string, payload: P) => Promise<R>,
  refresh: QueryKey, done?: (result: R, payload: P) => void) {
  const client = useQueryClient()
  const attempt = useRef<Attempt | null>(null)
  return useMutation({
    mutationFn: (payload: P) => {
      attempt.current = attemptFor(attempt.current, payload)
      return send(attempt.current.commandId, payload)
    },
    onSuccess: async (result, payload) => {
      attempt.current = null
      await client.invalidateQueries({ queryKey: refresh })
      done?.(result, payload)
    },
    // A refusal often means what is shown is old; the person's draft is kept either way.
    onError: () => void client.invalidateQueries({ queryKey: refresh }),
  })
}
