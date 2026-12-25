
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Bell } from 'lucide-react'
import { useRef } from 'react'
import { readAgentNotice } from '@/stream'
import { activityMessages } from './activity-messages'
import { noticeTitle } from './notice-item'
import { attachmentUrl, readAttachment, sendQueuedNow, unqueueMessage } from '@/api/threads'
import { hasMessageBox, offerToComposer } from './composer-inbox'
import { ApiError } from '@/api/error'
import { queuedQuery } from '@/api/threads'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'
import { ReadLine } from '../read-line'
import { useMessages } from '@/i18n'
import { conversationMessages } from './conversation-messages'
import { ImageZoom } from './image-zoom'
import { PassedFrom } from './pass-on'

/** One thing asked of Core about a waiting message. A press while another is on its way asks nothing,
 * and an ask that may have arrived keeps its command, so pressed again it is the same one. */
function useAsk<T>(ask: (id: string, command: string) => Promise<T>, refetch: () => Promise<void>, done?: (answer: T) => void) {
  const commands = useRef(new Map<string, string>())
  const locked = useRef(false)
  const { mutate, isPending, error } = useMutation({
    mutationFn: (id: string) => {
      const command = commands.current.get(id) ?? crypto.randomUUID()
      commands.current.set(id, command)
      return ask(id, command)
    },
    onSuccess: (answer, id) => {
      commands.current.delete(id)
      done?.(answer)
    },
    onError: (error, id) => {
      if (error instanceof ApiError && error.problem.kind === 'daemon' && error.problem.code === 'COMMAND_CONFLICT') commands.current.delete(id)
    },
    onSettled: async () => {
      await refetch()
      locked.current = false
    },
  })
  const press = (id: string) => {
    if (locked.current) return
    locked.current = true
    mutate(id)
  }
  return { press, isPending, error }
}

export function WaitingMessages({ threadId, running }: { threadId: string; running: boolean }) {
  const t = useMessages(conversationMessages)
  const say = useMessages(activityMessages)
  const queue = useQuery(queuedQuery(threadId))
  const queryClient = useQueryClient()
  const refetch = () =>
    queryClient.invalidateQueries({ queryKey: queuedQuery(threadId).queryKey })
  const sendNow = useAsk((id, command) => sendQueuedNow(threadId, id, command), refetch)
  const remove = useAsk((id, command) => unqueueMessage(threadId, id, command), refetch)
  const waiting = queue.data ?? []
  // Out of the queue first, so it is never both sent and in the box; its pictures are read before that.
  const takeBack = useAsk(async (id, command) => {
    const message = waiting.find(m => m.id === id)
    if (message === undefined || !hasMessageBox()) return null
    const images = await Promise.all((message.attachments ?? []).map(image => readAttachment(threadId, image)))
      .catch(() => { throw new Error(t('pictureUnread')) })
    await unqueueMessage(threadId, id, command)
    return { text: message.prompt, images }
  }, refetch, message => { if (message !== null) offerToComposer(message) })
  const error = sendNow.error ?? remove.error ?? takeBack.error
  if (waiting.length === 0) {
    return queue.error !== null && queue.data === undefined
      ? <div className="mx-auto w-full max-w-3xl px-6 pb-2"><ReadLine read={queue} unread={t('waitingUnread')} /></div> : null
  }
  return (
    <div className="mx-auto w-full max-w-3xl space-y-2 px-6 pb-2">
      <ReadLine read={queue} />
      <ul className="space-y-2" aria-label={t('waitingMessages')}>
        {waiting.map((m) => m.notice != null && m.notice.person !== true ? (
          <li key={m.id} className="surface-panel rounded-xl p-3 opacity-70">
            <div className="flex items-center gap-2.5 text-xs">
              <Bell aria-hidden className="size-3.5 shrink-0 text-accent-line/85" />
              <span dir="auto" className="font-medium text-foreground">
                {noticeTitle(readAgentNotice(m.notice.card), say)}
              </span>
              <span className="text-muted-foreground">{t(m.notice.waits ? 'waitingForTurn' : 'waitingForPlanner')}</span>
              {m.last_error != null && (
                <span className="text-destructive-foreground">{m.last_error}</span>
              )}
              <Button
                size="sm"
                variant="ghost"
                className="ms-auto"
                onClick={() => sendNow.press(m.id)}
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
            <PassedFrom card={m.notice?.card} />
            <div className="mt-1 flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
              <span>{t('waiting')}</span>
              {m.last_error != null && (
                <span className="text-destructive-foreground">{m.last_error}</span>
              )}
              <Button
                size="sm"
                variant="ghost"
                onClick={() => sendNow.press(m.id)}
                disabled={sendNow.isPending}
              >
                {running ? t('sendNow') : t('send')}
              </Button>
              <Button size="sm" variant="ghost" onClick={() => takeBack.press(m.id)} disabled={takeBack.isPending || remove.isPending}>
                {t('editWaiting')}
              </Button>
              <Button
                size="sm"
                variant="ghost"
                onClick={() => remove.press(m.id)}
                disabled={remove.isPending || takeBack.isPending}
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
