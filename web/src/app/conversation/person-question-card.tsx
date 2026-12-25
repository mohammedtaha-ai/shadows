// One job: a question the Planner or Shadows asked the person, drawn as buttons
// until it is answered, and as the chosen option after.

import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import { ApiError } from '@/api/error'
import { type NoCopy, readAskedChange, readAskedPermission } from '@/api/project-changes'
import { answerQuestion, readQuestionCard, saveAnsweredQuestion } from '@/api/questions'
import { invalidateEntries, type ThreadEntry } from '@/api/threads'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { activityMessages } from './activity-messages'
import { changeMessages } from './change-messages'
import { conversationMessages } from './conversation-messages'
import { useFocusReturn } from '../focus-return'
import { PathList } from '../works'
import { ChangeReasons } from './project-change'

function daemonCode(error: unknown): string | null {
  return error instanceof ApiError && error.problem.kind === 'daemon' ? error.problem.code : null
}

const WHY = {
  unsaved: 'whyUnsaved', ignored: 'whyIgnored', not_git: 'whyNoGit', no_commit: 'whyNoCommit',
} as const satisfies Record<NoCopy, keyof typeof changeMessages.en>

/** What the agent wants to write, and why it cannot be written in a copy. */
function AskedPermission({ asked: { paths, why, files } }: { asked: NonNullable<ReturnType<typeof readAskedPermission>> }) {
  const words = useMessages(changeMessages)
  return (
    <div className="space-y-2 text-xs text-muted-foreground">
      <div className="space-y-1"><p>{words('onceFiles')}</p><PathList label={words('onceFiles')} paths={paths} /></div>
      {why !== null && <div className="space-y-1">
        <p>{words(WHY[why])}</p>
        {files.length > 0 && <PathList label={words(WHY[why])} paths={files} />}
      </div>}
      <p>{words('onceEnds')}</p>
    </div>
  )
}

export function PersonQuestionCard({ entry }: { entry: ThreadEntry }) {
  const t = useMessages(conversationMessages)
  const say = useMessages(activityMessages)
  const words = useMessages(changeMessages)
  const card = readQuestionCard(entry.card)
  // Shadows' own question: Core stores it in English and says here what it is about.
  const change = readAskedChange(entry.card)
  const permission = readAskedPermission(entry.card)
  const labels = change !== null ? [words('keep'), words('makePlan')]
    : permission !== null ? [words('once'), words(permission.why === 'unsaved' ? 'committed' : 'no')]
    : card?.options ?? []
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
      await saveAnsweredQuestion(queryClient, entry.thread_id, card!.questionId, option)
    },
    onError: error => {
      const code = daemonCode(error)
      if (code === 'COMMAND_CONFLICT') {
        setClosed(true)
        invalidateEntries(queryClient, entry.thread_id)
      } else if (code === 'INVALID_COMMAND') {
        setClosed(true)
      }
    },
    onSettled: () => { locked.current = false },
  })
  const pressed = useFocusReturn(answer.isPending)
  if (card === null) {
    return <p dir="auto" className="text-xs text-faint-foreground">{entry.body}</p>
  }
  const chosen = card.chosen ?? (answer.isSuccess ? answer.variables.option : null)
  // A fork's copy names the thread asked; only that thread may answer it.
  const forked = card.threadId !== null && card.threadId !== entry.thread_id
  const offering = chosen === null && !closed && !forked
  const refused = daemonCode(answer.error) === 'INVALID_COMMAND' ? null : answer.error
  return (
    <section aria-label={t('question')} className="surface-glow space-y-3 rounded-lg p-4">
      <p dir="auto" className="text-sm font-medium whitespace-pre-wrap">
        {change !== null ? words('keepQuestion') : permission !== null ? words('onceQuestion') : card.question}
      </p>
      {permission !== null && <AskedPermission asked={permission} />}
      {change !== null && <>
        <ChangeReasons reasons={change.reasons} />
        {change.more > 0 && <p className="text-xs text-muted-foreground">{say('moreFiles', { count: change.more })}</p>}
        <p className="text-xs text-muted-foreground">{words('inFolder')}</p>
      </>}
      {offering ? (
        <div className="flex flex-wrap gap-2">
          {labels.map((label, index) => (
            <Button key={index} type="button" variant="outline" disabled={answer.isPending}
              onClick={e => {
                if (locked.current) return
                locked.current = true
                pressed(e.currentTarget)
                answer.mutate({ option: index })
              }}>
              {label}
            </Button>
          ))}
        </div>
      ) : chosen !== null ? (
        <p dir="auto" className="text-xs text-success">{t('youChose', { option: labels[chosen] ?? '' })}</p>
      ) : (
        <ul className="list-disc space-y-0.5 ps-5 text-xs text-muted-foreground">
          {labels.map((label, index) => <li key={index} dir="auto">{label}</li>)}
        </ul>
      )}
      {refused && <ErrorLine error={refused} />}
    </section>
  )
}
