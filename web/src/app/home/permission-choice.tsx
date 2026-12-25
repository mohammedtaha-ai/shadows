// One job: answering a permission beside its row, for this one time only.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef } from 'react'
import { type Attempt, attemptFor } from '@/api/command-id'
import { ApiError } from '@/api/error'
import { answerPermission, invalidatePermissions, waitingPermissionsQuery } from '@/api/permissions'
import { invalidateStanding, type StandingPlace } from '@/api/standing'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { conversationMessages } from '../conversation/conversation-messages'
import { ErrorLine } from '../error-line'

/** The choices that end with this request. A lasting one is made on the request's own card, which says
 * what it will cover; so is one of a kind this client does not know. */
const ONCE = [['allow_once', 'allowOnce'], ['reject_once', 'rejectOnce']] as const
/** A longer request is read on its card before it is answered. */
const READ_AT_A_GLANCE = 160

/** Draws nothing where the row's link is the only way to answer. */
export function PermissionChoice({ at, title }: { at: StandingPlace; title: string }) {
  const t = useMessages(conversationMessages)
  const client = useQueryClient()
  const { data } = useQuery(waitingPermissionsQuery)
  const request = data?.find(one => one.request_id === at.request_id && one.thread_id === at.thread_id)
  const attempt = useRef<Attempt | null>(null)
  const locked = useRef(false)
  /** The row that takes the keyboard when this one is answered and leaves. */
  const next = useRef<Element | null>(null)
  const refresh = () => Promise.all([invalidatePermissions(client), invalidateStanding(client)])
  const answer = useMutation({
    retry: false,
    mutationFn: ({ threadId, requestId, optionId }: { threadId: string; requestId: string; optionId: string }) => {
      attempt.current = attemptFor(attempt.current, { threadId, requestId, optionId })
      return answerPermission(threadId, requestId, optionId, attempt.current.commandId)
    },
    onSuccess: refresh,
    onError: async error => {
      locked.current = false
      if (error instanceof ApiError && error.problem.kind === 'daemon' &&
        (error.problem.code === 'PERMISSION_NOT_FOUND' || error.problem.code === 'PERMISSION_SETTLED')) await refresh()
    },
  })
  useEffect(() => () => {
    requestAnimationFrame(() => {
      if (document.activeElement === null || document.activeElement === document.body) {
        next.current?.querySelector<HTMLElement>('[data-row]')?.focus()
      }
    })
  }, [])
  const offered = title.length > READ_AT_A_GLANCE ? [] : ONCE.flatMap(([kind, label]) => {
    const option = request?.options.find(one => one.kind === kind)
    return option === undefined ? [] : [{ option, label }]
  })
  if (request === undefined || offered.length === 0) return null
  return (
    <div className="space-y-2 px-4 pb-3 ps-11">
      <div className="flex flex-wrap gap-2">
        {offered.map(({ option, label }) => (
          <Button key={option.option_id} type="button" size="sm" variant="outline" disabled={answer.isPending || answer.isSuccess}
            aria-label={`${t(label)}: ${title}`}
            onClick={event => {
              if (locked.current) return
              locked.current = true
              const row = event.currentTarget.closest('li')
              next.current = row?.nextElementSibling ?? row?.previousElementSibling ?? null
              answer.mutate({ threadId: request.thread_id, requestId: request.request_id, optionId: option.option_id })
            }}>
            {t(label)}
          </Button>
        ))}
      </div>
      {answer.error !== null && <ErrorLine error={answer.error} />}
    </div>
  )
}
