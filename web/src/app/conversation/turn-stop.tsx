// One job: why a turn stopped, in the reader's words, with the original text folded beside them.

import { CircleAlert, RotateCcw } from 'lucide-react'
import { useRef, useState } from 'react'
import type { Operation, ThreadEntry } from '@/api/threads'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { useMoment } from '../moment'
import { directionOf } from '../text-direction'
import { type SentMessage, sendAgain } from './composer-inbox'
import { conversationMessages } from './conversation-messages'
import { useFocusReturn } from './focus-return'
import { noticeOf } from './tool-text'
import { turnStopMessages } from './turn-stop-messages'

/** What signs each program in; the programs' own commands, never run from here. */
const SIGN_IN: Readonly<Record<string, string>> = { 'claude-code': 'claude auth login', codex: 'codex login' }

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
  const moment = useMoment()
  const pressed = useRef(false)
  const [sending, setSending] = useState(false)
  const [refused, setRefused] = useState(false)
  const returnFocus = useFocusReturn(sending)
  const { stop_cause: cause, limit } = operation
  if (cause === null) return null
  const message = newest ? messageOf(operation.id, entries, cut) : null
  // Core's own code for a restart is nobody's words; its cause says it.
  const original = operation.failure_reason ?? (cause === 'other' ? operation.interrupt_reason : null) ?? ''
  const title = {
    sign_in: t('signIn', { cli: label }),
    limit: t('limit'),
    restart: t('restart'),
    other: t(operation.status_kind === 'Interrupted' ? 'cut' : 'failed'),
  }[cause]
  const command = SIGN_IN[harness]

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
    <section data-turn-stop aria-label={title} className="surface-panel space-y-2 rounded-xl px-4 py-3 text-sm">
      <p className="flex items-center gap-2 font-medium text-foreground">
        <CircleAlert aria-hidden className="size-4 shrink-0 text-warning" />
        <span dir="auto">{title}</span>
      </p>
      {cause === 'limit' && <p className="text-muted-foreground">
        {t('limitEnds', { time: limit?.reported === true && limit.resets_at !== null ? moment(limit.resets_at * 1000) : t('timeUnknown') })}
      </p>}
      {newest && cause === 'sign_in' && command !== undefined && <div className="space-y-1.5 text-muted-foreground">
        <p>{t('signInCommand')}</p>
        <p><code dir="ltr" className="rounded bg-muted px-1.5 py-0.5 font-mono text-xs text-foreground select-all">{command}</code></p>
        {harness === 'codex' && <p>{t('signInCodexHome', { name: 'CODEX_HOME' })}</p>}
      </div>}
      {newest && !(cause === 'sign_in' && command !== undefined) && <p className="text-muted-foreground">
        {t(({ sign_in: 'signInOther', limit: 'limitNext', restart: 'restartNext', other: 'otherNext' } as const)[cause])}
      </p>}
      {original !== '' && <details className="text-xs text-muted-foreground">
        <summary className="w-fit cursor-pointer rounded outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/60">{t('original')}</summary>
        <p dir={directionOf(original)} className="mt-1.5 rounded-lg bg-muted/50 px-3 py-2 text-start break-words whitespace-pre-wrap">{original}</p>
      </details>}
      {message !== null &&<div className="flex flex-wrap items-center gap-2">
        <Button type="button" size="sm" variant="outline" disabled={sending} onClick={e => void again(message, e.currentTarget)}>
          <RotateCcw aria-hidden />{t('sendAgain')}
        </Button>
        {refused && <p role="status" className="text-xs text-muted-foreground">{say('sessionNotReady')}</p>}
      </div>}
    </section>
  )
}
