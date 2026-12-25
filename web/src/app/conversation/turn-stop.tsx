// One job: why a turn stopped, and sending its message again.

import { RotateCcw } from 'lucide-react'
import { useRef, useState } from 'react'
import type { Operation, ThreadEntry } from '@/api/threads'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { type SentMessage, sendAgain } from './composer-inbox'
import { conversationMessages } from './conversation-messages'
import { useFocusReturn } from '../focus-return'
import { StopNote } from './stop-note'
import { noticeOf } from './tool-text'
import { turnStopMessages } from './turn-stop-messages'

/** What the person wrote in turn `operationId`, when `entries` hold all of it and it can go again as
 * it went. `cut` says that older entries exist before them. A task it pointed at is known here by
 * name only, so such a message does not. */
function messageOf(operationId: string, entries: readonly ThreadEntry[], cut: boolean): SentMessage | null {
  if (cut && entries[0]?.operation_id === operationId) return null
  const written = entries.filter(entry => entry.operation_id === operationId && entry.kind === 'UserMessage')
  const [first] = written
  if (first === undefined || written.some(entry => noticeOf(entry) !== null || entry.refs.length > 0)) return null
  return {
    threadId: first.thread_id,
    operationId,
    text: written.map(entry => entry.body).filter(body => body !== '').join('\n\n'),
    attachments: written.flatMap(entry => entry.attachments.map(image => image.id)),
  }
}

export function TurnStop({ operation, harness, label, newest, entries, cut }: {
  operation: Operation
  harness: string
  /** The harness's name. */
  label: string
  /** The conversation stands where this turn left it: what to do next is worth saying. */
  newest: boolean
  /** The entries that are loaded, in which the person's message is found. */
  entries: readonly ThreadEntry[]
  /** Older entries exist and are not loaded. */
  cut: boolean
}) {
  const t = useMessages(turnStopMessages)
  const say = useMessages(conversationMessages)
  const pressed = useRef(false)
  const [sending, setSending] = useState(false)
  const [refused, setRefused] = useState(false)
  const returnFocus = useFocusReturn(sending)
  const { stop_cause: cause, limit } = operation
  if (cause === null) return null
  const message = newest ? messageOf(operation.id, entries, cut) : null
  // Core's own code for a restart is nobody's words; its cause says it.
  const original = operation.failure_reason ?? (cause === 'other' ? operation.interrupt_reason : null) ?? ''

  const again = async (sent: SentMessage, button: HTMLElement) => {
    if (pressed.current) return
    const delivery = sendAgain(sent)
    setRefused(delivery === null)
    if (delivery === null) return
    pressed.current = true
    returnFocus(button)
    setSending(true)
    await delivery
    pressed.current = false
    setSending(false)
  }

  return (
    <StopNote of="reply" by={cause} cut={operation.status_kind === 'Interrupted'} limit={limit} harness={harness} label={label}
      next={newest} original={original}>
      {message !== null && <div className="flex flex-wrap items-center gap-2">
        <Button type="button" size="sm" variant="outline" disabled={sending} onClick={e => void again(message, e.currentTarget)}>
          <RotateCcw aria-hidden />{t('sendAgain')}
        </Button>
        {refused && <p role="status" className="text-xs text-muted-foreground">{say('sessionNotReady')}</p>}
      </div>}
    </StopNote>
  )
}
