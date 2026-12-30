
import { tr } from '@/i18n'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Bell } from 'lucide-react'
import { useRef } from 'react'
import { readAgentNotice, readIntakeNotice } from '@/stream'
import { noticeTitle } from './notice-item'
import { attachmentUrl, sendQueuedNow, unqueueMessage } from '@/api/threads'
import { ApiError } from '@/api/error'
import { queuedQuery } from '@/api/threads'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'
import { QuotedText } from '@/app/quote'
import { MarkedPages, readMarked } from '@/app/page-marks'
import { ImageZoom } from './image-zoom'

export function WaitingMessages({ threadId, running }: { threadId: string; running: boolean }) {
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
      <ul className="space-y-2" aria-label={tr('conversation.waitingMessages')}>
        {waiting.map((m) => m.notice != null ? (
          <li key={m.id} className="surface-panel rounded-xl p-3 opacity-70">
            <div className="flex items-center gap-2.5 text-xs">
              <Bell aria-hidden className="size-3.5 shrink-0 text-accent-line/85" />
              <span dir="auto" className="font-medium text-foreground">
                {noticeTitle(readIntakeNotice(m.notice.card) ?? readAgentNotice(m.notice.card))}
              </span>
              <span className="text-muted-foreground">{tr('conversation.waitingForThePlanner')}</span>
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
                {running ? tr('conversation.sendNow') : tr('conversation.send')}
              </Button>
            </div>
          </li>
        ) : (
          <li
            key={m.id}
            className="ms-auto max-w-[80%] rounded-xl border border-border/60 bg-muted/40 px-3 py-2 opacity-70"
          >
            {(m.attachments ?? []).map(id => <ImageZoom key={id} src={attachmentUrl(threadId, id)} alt={tr('conversation.queuedImage')} className="size-24 rounded object-cover" />)}
            <Prompt text={m.prompt} />
            <div className="mt-1 flex items-center gap-2 text-xs text-muted-foreground">
              <span>{tr('conversation.waiting')}</span>
              {m.last_error != null && (
                <span className="text-destructive-foreground">{m.last_error}</span>
              )}
              <Button
                size="sm"
                variant="ghost"
                onClick={() => sendNow.mutate(m.id)}
                disabled={sendNow.isPending}
              >
                {running ? tr('conversation.sendNow') : tr('conversation.send')}
              </Button>
              <Button
                size="sm"
                variant="ghost"
                onClick={() => remove.mutate(m.id)}
                disabled={remove.isPending}
              >
                {tr('conversation.remove')}
              </Button>
            </div>
          </li>
        ))}
      </ul>
      {error !== null && <ErrorLine error={error} />}
    </div>
  )
}

/** A waiting message's words, and its marks as their cards. Its pictures stay above: the queue names none. */
function Prompt({ text }: { text: string }) {
  const marked = readMarked(text)
  if (marked === null) return <div className="text-sm text-foreground"><QuotedText text={text} /></div>
  return (
    <div className="space-y-2 text-sm text-foreground">
      {marked.words !== '' && <QuotedText text={marked.words} />}
      <MarkedPages pages={marked.pages} pictures={null} />
    </div>
  )
}
