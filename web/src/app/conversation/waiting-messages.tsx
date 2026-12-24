
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Bell } from 'lucide-react'
import { useRef } from 'react'
import { readAgentNotice } from '@/stream'
import { activityMessages } from './activity-messages'
import { noticeTitle } from './notice-item'
import { attachmentUrl, sendQueuedNow, unqueueMessage } from '@/api/threads'
import { ApiError } from '@/api/error'
import { queuedQuery } from '@/api/threads'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'
import { useMessages } from '@/i18n'
import { conversationMessages } from './conversation-messages'
import { ImageZoom } from './image-zoom'

export function WaitingMessages({ threadId, running }: { threadId: string; running: boolean }) {
  const t = useMessages(conversationMessages)
  const say = useMessages(activityMessages)
  const queue = useQuery(queuedQuery(threadId))
  const queryClient = useQueryClient()
  const refetch = () =>
    queryClient.invalidateQueries({ queryKey: queuedQuery(threadId).queryKey })
  const sendCommands = useRef(new Map<string, string>())
  const sendNow = useMutation({
    mutationFn: (id: string) => {
      const command = sendCommands.current.get(id) ?? crypto.randomUUID()
      sendCommands.current.set(id, command)
      return sendQueuedNow(threadId, id, command)
    },
    onSuccess: (_answer, id) => { sendCommands.current.delete(id) },
    onError: (error, id) => {
      if (error instanceof ApiError && error.problem.kind === 'daemon' && error.problem.code === 'COMMAND_CONFLICT') sendCommands.current.delete(id)
    },
    onSettled: refetch,
  })
  const remove = useMutation({
    mutationFn: (id: string) => unqueueMessage(threadId, id, crypto.randomUUID()),
    onSettled: refetch,
  })
  const waiting = queue.data ?? []
  if (waiting.length === 0) return null
  const error = sendNow.error ?? remove.error
  return (
    <div className="mx-auto w-full max-w-3xl space-y-2 px-6 pb-2">
      <ul className="space-y-2" aria-label={t('waitingMessages')}>
        {waiting.map((m) => m.notice != null ? (
          <li key={m.id} className="surface-panel rounded-xl p-3 opacity-70">
            <div className="flex items-center gap-2.5 text-xs">
              <Bell aria-hidden className="size-3.5 shrink-0 text-accent-line/85" />
              <span dir="auto" className="font-medium text-foreground">
                {noticeTitle(readAgentNotice(m.notice.card), say)}
              </span>
              <span className="text-muted-foreground">{t('waitingForPlanner')}</span>
              {m.last_error != null && (
                <span className="text-destructive-foreground">{m.last_error}</span>
              )}
              <Button
                size="sm"
                variant="ghost"
                className="ms-auto"
                onClick={() => sendNow.mutate(m.id)}
                disabled={sendNow.isPending}
              >
                {running ? t('sendNow') : t('send')}
              </Button>
            </div>
          </li>
        ) : (
          <li
            key={m.id}
            className="ms-auto max-w-[80%] rounded-xl border border-border/60 bg-muted/40 px-3 py-2 opacity-70"
          >
            {(m.attachments ?? []).map(id => <ImageZoom key={id} src={attachmentUrl(threadId, id)} alt={t('queuedImage')} className="size-24 rounded object-cover" />)}
            <p dir="auto" className="whitespace-pre-wrap text-sm text-foreground">
              {m.prompt}
            </p>
            <div className="mt-1 flex items-center gap-2 text-xs text-muted-foreground">
              <span>{t('waiting')}</span>
              {m.last_error != null && (
                <span className="text-destructive-foreground">{m.last_error}</span>
              )}
              <Button
                size="sm"
                variant="ghost"
                onClick={() => sendNow.mutate(m.id)}
                disabled={sendNow.isPending}
              >
                {running ? t('sendNow') : t('send')}
              </Button>
              <Button
                size="sm"
                variant="ghost"
                onClick={() => remove.mutate(m.id)}
                disabled={remove.isPending}
              >
                {t('remove')}
              </Button>
            </div>
          </li>
        ))}
      </ul>
      {error !== null && <ErrorLine error={error} />}
    </div>
  )
}
