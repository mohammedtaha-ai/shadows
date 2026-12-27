// One job: a question the Planner asked the person, drawn as buttons until it
// is answered, and as the chosen option after.

import { tr } from '@/i18n'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import { invalidateAllWaiting } from '@/api/design'
import { daemonCode } from '@/api/error'
import { answerQuestion, readQuestionCard, saveAnsweredQuestion } from '@/api/questions'
import type { ThreadEntry } from '@/api/threads'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'

export function PersonQuestionCard({ entry }: { entry: ThreadEntry }) {
  const card = readQuestionCard(entry.card)
  const queryClient = useQueryClient()
  const attempt = useRef<Attempt | null>(null)
  const locked = useRef(false)
  // The card never offers buttons again once Core says it was answered or is another conversation's.
  const [closed, setClosed] = useState(false)
  const answer = useMutation({
    retry: false,
    mutationFn: ({ option }: { option: number }) => {
      attempt.current = attemptFor(attempt.current, { question: card?.questionId, option })
      return answerQuestion(entry.thread_id, card!.questionId, option, attempt.current.commandId)
    },
    onSuccess: async (_queued, { option }) => {
      attempt.current = null
      invalidateAllWaiting(queryClient)
      await saveAnsweredQuestion(queryClient, entry.thread_id, card!.questionId, option)
    },
    onError: error => {
      const code = daemonCode(error)
      if (code === 'COMMAND_CONFLICT') {
        setClosed(true)
        void saveAnsweredQuestion(queryClient, entry.thread_id, card!.questionId)
      } else if (code === 'INVALID_COMMAND') {
        setClosed(true)
      }
    },
    onSettled: () => { locked.current = false },
  })
  if (card === null) {
    return <p dir="auto" className="text-xs text-faint-foreground">{entry.body}</p>
  }
  const chosen = card.chosen ?? (answer.isSuccess ? answer.variables.option : null)
  // A fork's copy names the thread asked; only that thread may answer it.
  const forked = card.threadId !== null && card.threadId !== entry.thread_id
  const offering = chosen === null && !closed && !forked
  const refused = daemonCode(answer.error) === 'INVALID_COMMAND' ? null : answer.error
  return (
    <section aria-label={tr('conversation.question')} className="surface-glow space-y-3 rounded-lg p-4">
      <p dir="auto" className="text-sm font-medium whitespace-pre-wrap">{card.question}</p>
      {offering ? (
        <div className="flex flex-wrap gap-2">
          {card.options.map((label, index) => (
            <Button key={index} type="button" variant="outline" disabled={answer.isPending}
              onClick={() => {
                if (locked.current) return
                locked.current = true
                answer.mutate({ option: index })
              }}>
              {label}
            </Button>
          ))}
        </div>
      ) : chosen !== null ? (
        <p dir="auto" className="text-xs text-success">{tr('conversation.youChose2', { options: card.options[chosen] ?? '' })}</p>
      ) : (
        <ul className="list-disc space-y-0.5 ps-5 text-xs text-muted-foreground">
          {card.options.map((label, index) => <li key={index} dir="auto">{label}</li>)}
        </ul>
      )}
      {refused && <ErrorLine error={refused} />}
    </section>
  )
}
