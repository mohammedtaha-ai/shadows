// One job: sending one change to the structure a project follows: one press is one command, and its answer is what the page shows.

import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useRef } from 'react'
import { type Attempt, attemptFor } from '@/api/command-id'
import { ApiError } from '@/api/error'
import { chooseStructure, type ExceptionAsk, grantException, type ProjectStructure, saveStructureAnswer, withdrawException } from '@/api/structures'

export type StructureChange =
  | { kind: 'choose'; id: string; number: number }
  | { kind: 'grant'; ask: ExceptionAsk }
  | { kind: 'withdraw'; exception: string }

function send(projectId: string, commandId: string, change: StructureChange): Promise<ProjectStructure> {
  if (change.kind === 'choose') return chooseStructure(projectId, commandId, change.id, change.number)
  if (change.kind === 'grant') return grantException(projectId, commandId, change.ask)
  return withdrawException(projectId, commandId, change.exception)
}

/** The same change pressed again after a lost answer is the same command. */
export function useStructureChange(projectId: string, onSaved: () => void) {
  const client = useQueryClient()
  const attempt = useRef<Attempt | null>(null)
  return useMutation({
    networkMode: 'always',
    mutationFn: (change: StructureChange) => {
      attempt.current = attemptFor(attempt.current, change)
      return send(projectId, attempt.current.commandId, change)
    },
    onSuccess: async answer => {
      attempt.current = null
      await saveStructureAnswer(client, projectId, answer)
      onSaved()
    },
    onError: error => {
      if (error instanceof ApiError && error.problem.kind === 'daemon' && error.problem.code === 'COMMAND_CONFLICT') attempt.current = null
    },
  })
}
