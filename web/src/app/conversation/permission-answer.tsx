import { cn } from 'cn'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useId, useRef, type ReactNode } from 'react'
import { answerPermission, invalidatePermissions, type WaitingPermission } from '@/api/permissions'
import { attemptFor, type Attempt } from '@/api/command-id'
import { ApiError } from '@/api/error'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { useMoment } from '../moment'
import { conversationMessages } from './conversation-messages'
import { useFocusReturn } from '../focus-return'
import { PermissionDetails } from './permission-details'
import { permissionMessages } from './permission-messages'
import { type Holds, useOptionWords } from './permission-words'

type Option = WaitingPermission['options'][number]

/** The kinds in the order they are offered, whatever order the provider sent: what ends with this
 * request first. A kind this client does not know stands before the lasting ones. */
const KINDS = {
  allow_once: { rank: 0, label: 'allowOnce', lasting: false },
  reject_once: { rank: 1, label: 'rejectOnce', lasting: false },
  reject_always: { rank: 3, label: 'rejectAlways', lasting: true },
  allow_always: { rank: 4, label: 'allowAlways', lasting: true },
} as const satisfies Record<string, { rank: number; label: keyof typeof conversationMessages.en; lasting: boolean }>

/** The groups in the order they are offered, each under what its answers cover, where that is known. */
const GROUPS = ['once', 'unknown', 'session', 'mode', 'project'] as const satisfies readonly (Holds | 'unknown')[]

const kindOf = (option: Option) => Object.hasOwn(KINDS, option.kind) ? KINDS[option.kind as keyof typeof KINDS] : undefined

export function PermissionAnswer({ request, agent, children }: {
  request?: WaitingPermission
  /** Who asks, where the page around it does not say so. */
  agent?: string
  children?: ReactNode
}) {
  const t = useMessages(conversationMessages)
  const moment = useMoment()
  const meaning = useId()
  const client = useQueryClient()
  const attempt = useRef<Attempt | null>(null)
  const locked = useRef(false)
  const answer = useMutation({
    retry: false,
    mutationFn: ({ request: pending, optionId }: { request: WaitingPermission; optionId: string }) => {
      const { thread_id: threadId, request_id: requestId } = pending
      attempt.current = attemptFor(attempt.current, { threadId, requestId, optionId })
      return answerPermission(threadId, requestId, optionId, attempt.current.commandId)
    },
    onSuccess: async () => { attempt.current = null; await invalidatePermissions(client) },
    onError: async error => {
      if (error instanceof ApiError && error.problem.kind === 'daemon' &&
        (error.problem.code === 'PERMISSION_NOT_FOUND' || error.problem.code === 'PERMISSION_SETTLED')) {
        await invalidatePermissions(client)
      }
    },
    onSettled: () => { locked.current = false },
  })
  const pressed = useFocusReturn(answer.isPending)
  const waiting = request && !answer.isSuccess
  const options = [...request?.options ?? []].sort((a, b) => (kindOf(a)?.rank ?? 2) - (kindOf(b)?.rank ?? 2))
  const words = useOptionWords()
  const own = useMessages(permissionMessages)
  // A lasting option in words this page does not know is said to last the longest it may.
  const holds = (option: Option): Holds | 'unknown' => {
    const known = words(option.name, option.kind)
    const kind = kindOf(option)
    return known !== null ? known.holds : kind === undefined ? 'unknown' : kind.lasting ? 'project' : 'once'
  }

  const choice = (option: Option) => {
    const kind = kindOf(option)
    const known = words(option.name, option.kind)
    // What it does by its kind, beside words that only their provider can explain.
    const label = known === null && kind ? t(kind.label) : undefined
    return (
      <Button key={option.option_id} type="button" variant={kind?.lasting ? 'ghost' : 'outline'} disabled={answer.isPending}
        aria-describedby={kind?.lasting ? `${meaning}-${holds(option)}` : undefined} title={known === null ? undefined : option.name}
        className="h-auto min-h-8 max-w-full shrink flex-wrap justify-start py-1 text-start whitespace-normal"
        onClick={e => {
          if (locked.current || request === undefined) return
          locked.current = true
          pressed(e.currentTarget)
          answer.mutate({ request, optionId: option.option_id })
        }}>
        {known !== null ? <span>{known.text}</span> : label === undefined ? <bdi>{option.name}</bdi>
          : <>{label} <bdi className="text-xs font-normal text-muted-foreground">{option.name}</bdi></>}
      </Button>
    )
  }

  return (
    <>
      {waiting && <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
        <p className="inline-flex items-center gap-1.5 rounded-full border border-current px-2.5 py-0.5 text-xs font-semibold text-warning">
          {t('waitingApproval')}
        </p>
        <p className="text-xs text-muted-foreground">
          {agent === undefined ? t('since', { time: moment(request.asked_at) })
            : <><bdi className="font-medium text-foreground">{agent}</bdi> {t('askingSince', { time: moment(request.asked_at) })}</>}
        </p>
      </div>}
      {children}
      {waiting && request.details && <PermissionDetails details={request.details} />}
      {waiting && GROUPS.map(group => {
        const offered = options.filter(option => holds(option) === group)
        if (offered.length === 0) return null
        const covers = { once: own('onceAnswer'), unknown: null, session: own('sessionAnswer'), mode: own('modeAnswer'), project: t('lastingAnswer') }[group]
        return <div key={group} role="group" aria-labelledby={covers === null ? undefined : `${meaning}-${group}`}
          className={cn('space-y-1', group !== 'once' && group !== 'unknown' && 'border-t border-border/60 pt-2')}>
          {covers !== null && <p id={`${meaning}-${group}`} className="text-xs text-muted-foreground">{covers}</p>}
          <div className="flex flex-wrap gap-2">{offered.map(choice)}</div>
        </div>
      })}
      {answer.error && <ErrorLine error={answer.error} />}
    </>
  )
}
