import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import { type Attempt, attemptFor } from '@/api/command-id'
import { outcomeQuery, partQuery } from '@/api/design'
import { ApiError } from '@/api/error'
import { anchorQuery, resendContext, saveAnchorAnswer, setAnchor, type ThreadPlanningAnchor } from '@/api/planning-context'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { ReadLine } from '../read-line'
import { conversationMessages } from './conversation-messages'
import { AnchorPicker } from './anchor-picker'
import { anchorWriteKey, anchorWriteRefused, readAnchorRecovery, useAnchorRecovery } from './carried-send'

const pendingChanges = new Map<string, {
  value: ThreadPlanningAnchor | null; attempt: Attempt; refused: boolean
}>()

export function AnchorChip({ projectId, threadId }: { projectId: string; threadId: string }) {
  const t = useMessages(conversationMessages)
  const queryClient = useQueryClient()
  const selected = useQuery(anchorQuery(threadId))
  const anchor = selected.data?.anchor
  const kind = anchor?.kind
  const part = useQuery({ ...partQuery(projectId, anchor?.id ?? ''), enabled: kind === 'part' })
  const outcome = useQuery({ ...outcomeQuery(projectId, anchor?.id ?? ''), enabled: kind === 'outcome' })
  const name = kind === 'part' ? part.data?.part.content.title : outcome.data?.outcome.content.title
  const detailError = kind === 'part' ? part.error : outcome.error
  const removed = detailError instanceof ApiError && 'status' in detailError.problem && detailError.problem.status === 404

  const [picking, setPicking] = useState(false)
  const recovering = useAnchorRecovery(threadId) !== null
  const writing = useIsMutating({ mutationKey: anchorWriteKey(threadId), exact: true }) > 0
  const resendAttempt = useRef<Attempt | null>(null)
  const change = useMutation({
    mutationKey: anchorWriteKey(threadId),
    scope: { id: threadId },
    mutationFn: async (value: ThreadPlanningAnchor | null) => {
      if (readAnchorRecovery(threadId) !== null) throw new Error(t('resolveAnchor'))
      const previous = pendingChanges.get(threadId)
      const attempt = attemptFor(previous?.attempt ?? null, { threadId, anchor: value })
      if (previous !== undefined && previous.attempt !== attempt && !previous.refused) {
        try {
          const answer = await setAnchor(threadId, previous.attempt.commandId, previous.value)
          await saveAnchorAnswer(queryClient, threadId, answer)
        } catch (error) {
          if (!anchorWriteRefused(error)) throw error
        }
      }
      try {
        const answer = await setAnchor(threadId, attempt.commandId, value)
        pendingChanges.delete(threadId)
        return answer
      } catch (error) {
        pendingChanges.set(threadId, { value, attempt, refused: anchorWriteRefused(error) })
        throw error
      }
    },
    onSuccess: async answer => {
      await saveAnchorAnswer(queryClient, threadId, answer)
      setPicking(false)
    },
  })
  const resend = useMutation({
    mutationFn: () => {
      resendAttempt.current = attemptFor(resendAttempt.current, { threadId })
      return resendContext(threadId, resendAttempt.current.commandId)
    },
    onSuccess: () => { resendAttempt.current = null },
  })
  const busy = writing || resend.isPending
  const anchorBusy = busy || recovering
  const error = resend.error ?? (picking ? null : change.error)
  const openPicker = () => { change.reset(); setPicking(true) }

  return <div className="space-y-1">
    <div className="flex flex-wrap items-center gap-x-2 text-xs text-muted-foreground">
      {anchor === null && <span>{t('notAnchored')}</span>}
      {anchor != null && <span>
        {removed ? t(kind === 'part' ? 'anchorPartRemoved' : 'anchorOutcomeRemoved') : name === undefined ? t('planningAnchor') : <>{t('anchoredAt')} <bdi>{name}</bdi></>}
      </span>}
      {anchor === null && <Button variant="ghost" size="xs" disabled={anchorBusy} onClick={openPicker}>{t('anchorEllipsis')}</Button>}
      {anchor != null && <>
        {!removed && <Button variant="ghost" size="xs" disabled={anchorBusy} onClick={openPicker}>{t('change')}</Button>}
        <Button variant="ghost" size="xs" disabled={anchorBusy} onClick={() => change.mutate(null)}>{t('clear')}</Button>
      </>}
      <Button variant="ghost" size="xs" disabled={busy} onClick={() => resend.mutate()}>{t('sendContextAgain')}</Button>
    </div>
    {resend.isSuccess && <p role="status" className="text-xs text-muted-foreground">{t('carriesAgain')}</p>}
    <ReadLine read={removed ? selected : [selected, kind === 'part' ? part : outcome]} />
    {error && <ErrorLine error={error} />}
    {picking && <AnchorPicker projectId={projectId} pending={anchorBusy} error={change.error}
      onChoose={value => change.mutate(value)} onClose={() => setPicking(false)} />}
  </div>
}
