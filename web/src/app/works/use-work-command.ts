// One job: sending a person's decision on a work: one press is one command, and a lost answer is asked for again as the same one.

import { useMutation } from '@tanstack/react-query'
import { useRef } from 'react'
import { type Attempt, attemptFor } from '@/api/command-id'
import { ApiError } from '@/api/error'

export interface WorkCommand<Input, Answer> {
  /** Sends `input` unless one is on its way. */
  press: (input: Input) => void
  readonly pending: boolean
  readonly error: Error | null
  readonly answer: Answer | undefined
  /** What the last press asked for. */
  readonly asked: Input | undefined
  /** Core may have done it although no answer came. */
  readonly inDoubt: boolean
  forget: () => void
}

/** Hold this where it outlives the dialog that offers it, so a dialog opened again repeats the same command. */
export function useWorkCommand<Input, Answer>(
  send: (input: Input, commandId: string) => Promise<Answer>,
  onAnswer: (answer: Answer, input: Input) => Promise<unknown> | void,
  onRefused?: (error: Error, input: Input) => void,
): WorkCommand<Input, Answer> {
  const attempt = useRef<Attempt | null>(null)
  // A second press can come before the page has drawn the first as pending.
  const locked = useRef(false)
  const command = useMutation({
    networkMode: 'always',
    mutationFn: (input: Input) => {
      attempt.current = attemptFor(attempt.current, input)
      return send(input, attempt.current.commandId)
    },
    onSuccess: (answer, input) => {
      attempt.current = null
      return onAnswer(answer, input)
    },
    onError: (error: Error, input) => {
      if (error instanceof ApiError && error.problem.kind === 'daemon' && error.problem.code === 'COMMAND_CONFLICT') attempt.current = null
      onRefused?.(error, input)
    },
    onSettled: () => { locked.current = false },
  })
  return {
    press: input => {
      if (locked.current) return
      locked.current = true
      command.mutate(input)
    },
    pending: command.isPending,
    error: command.error,
    answer: command.data,
    asked: command.variables,
    inDoubt: command.isPending || (command.error instanceof ApiError
      && (command.error.problem.kind === 'unreachable' || command.error.problem.kind === 'timeout' || (command.error.problem.status ?? 0) >= 500)),
    forget: command.reset,
  }
}
