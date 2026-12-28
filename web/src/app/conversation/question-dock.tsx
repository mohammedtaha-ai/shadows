// One job: the Planner's question that waits for the person, asked just above the message box, where
// they answer: a click on an option, or their own words in the box.

import { tr } from '@/i18n'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { MessageCircleQuestion } from 'lucide-react'
import { useRef } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import { invalidateAllWaiting } from '@/api/design'
import { daemonCode } from '@/api/error'
import { answerQuestion, readQuestionCard, saveAnsweredQuestion } from '@/api/questions'
import type { ThreadEntry } from '@/api/threads'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'

/** `left` counts this question and those after it. `onRefused`: Core will never take an answer to it here. */
export function QuestionDock({ entry, left, onRefused }: {
  entry: ThreadEntry
  left: number
  onRefused: (entryId: string) => void
}) {
  const card = readQuestionCard(entry.card)
  const queryClient = useQueryClient()
  const attempt = useRef<Attempt | null>(null)
  const locked = useRef(false)
  const answer = useMutation({
    retry: false,
    mutationFn: (option: number) => {
      attempt.current = attemptFor(attempt.current, { question: card?.questionId, option })
      return answerQuestion(entry.thread_id, card!.questionId, option, attempt.current.commandId)
    },
    onSuccess: async (_queued, option) => {
      attempt.current = null
      invalidateAllWaiting(queryClient)
      await saveAnsweredQuestion(queryClient, entry.thread_id, card!.questionId, option)
    },
    onError: error => {
      const code = daemonCode(error)
      if (code !== 'COMMAND_CONFLICT' && code !== 'INVALID_COMMAND') return
      onRefused(entry.id)
      if (code === 'COMMAND_CONFLICT') void saveAnsweredQuestion(queryClient, entry.thread_id, card!.questionId)
    },
    onSettled: () => { locked.current = false },
  })
  if (card === null) return null
  return (
    <div className="mx-auto w-full max-w-3xl px-6 pb-3">
      <section aria-label={tr('conversation.question')} className="surface-glow max-h-[45vh] space-y-3 overflow-y-auto rounded-2xl p-4">
        <p className="flex items-center gap-2 text-xs font-medium text-accent-line">
          <MessageCircleQuestion aria-hidden className="size-4 shrink-0" />
          {tr('conversation.questionForYou')}
          {left > 1 && <span className="ms-auto text-muted-foreground">{tr('conversation.questionsLeft', { count: left })}</span>}
        </p>
        <p dir="auto" className="text-lead text-sm font-medium whitespace-pre-wrap">{card.question}</p>
        <div className="grid gap-2 sm:grid-cols-2">
          {card.options.map((label, index) => (
            <Button key={index} type="button" variant="outline" disabled={answer.isPending}
              className="h-auto min-h-9 justify-start whitespace-normal py-2 text-start"
              onClick={() => {
                if (locked.current) return
                locked.current = true
                answer.mutate(index)
              }}>
              <bdi>{label}</bdi>
            </Button>
          ))}
        </div>
        <p className="text-xs text-muted-foreground">{tr('conversation.orAnswerInYourWords')}</p>
        {answer.error && <ErrorLine error={answer.error} />}
      </section>
    </div>
  )
}
