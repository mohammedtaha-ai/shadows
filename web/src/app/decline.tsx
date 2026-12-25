// One job: declining a proposal, and telling its conversation why.
//
// Core's refusal carries no reason, so the words go as the person's next message, once Core has
// declined. Words that did not get there stay here, also after a reload, until they are sent or dropped.

import { useRef, useState } from 'react'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { CardMessageForm } from './card-message-form'
import { useCardMessage } from './card-message'
import { declineMessages } from './decline-messages'
import { returnFocus, useFocusReturn } from './focus-return'

export function Decline({ threadId, about, name, canDecline, busy, onDecline, onDone }: {
  /** The conversation that proposed it; none for an agent from outside, which hears no reason. */
  threadId: string | null
  /** The proposal, among the cards of its conversation. */
  about: string
  /** The proposal as the message names it. */
  name: string
  canDecline: boolean
  busy: boolean
  /** Asks Core; answers whether it declined. */
  onDecline: () => Promise<boolean>
  /** Nothing of this answer waits here any more; `told` when the conversation has the reason. */
  onDone?: (told: boolean) => void
}) {
  const t = useMessages(declineMessages)
  const message = useCardMessage(threadId, about)
  const [open, setOpen] = useState(message.text !== '')
  const [asked, setAsked] = useState(false)
  /** What the press under way began with: the refusal, or only the words left over from one. */
  const [working, setWorking] = useState<'decline' | 'send' | null>(null)
  const [declined, setDeclined] = useState(false)
  const [arrived, setArrived] = useState(false)
  const locked = useRef(false)
  const why = useRef<HTMLButtonElement>(null)
  const pressed = useFocusReturn(working !== null)
  const reason = message.text.trim()
  const declines = canDecline && !declined
  const refuses = working === null ? declines : working === 'decline'

  const submit = async (control: HTMLElement) => {
    if (locked.current) return
    locked.current = true
    pressed(control)
    setWorking(declines ? 'decline' : 'send')
    try {
      if (declines) {
        if (!await onDecline()) {
          if (reason === '') onDone?.(false)
          return
        }
        setDeclined(true)
      }
      if (reason !== '' && !await message.send(t('declinedProposal', { name, reason }))) return
      setArrived(reason !== '')
      setOpen(false)
      onDone?.(reason !== '')
    } finally {
      locked.current = false
      setWorking(null)
    }
  }
  const dismiss = () => {
    message.setText('')
    setOpen(false)
    if (!declines) onDone?.(false)
    requestAnimationFrame(() => returnFocus(why.current))
  }

  if (open && (declines || reason !== '' || working !== null)) {
    return <>
      {!refuses && working === null && <p role="status" className="w-full text-xs text-foreground">{t('notSentYet')}</p>}
      <CardMessageForm message={message} label={t('whyLabel')} hint={t('whyHint')} note={t('whyNote')}
        submit={reason === '' ? t('decline') : t(refuses ? 'declineAndSend' : 'sendOnly')}
        dismiss={t(refuses ? 'cancel' : 'discard')} busy={busy || working !== null} opened={asked}
        canSubmit={declines || reason !== ''} onSubmit={control => void submit(control)} onDismiss={dismiss} />
    </>
  }
  if (arrived) return <p role="status" className="w-full text-xs text-muted-foreground">{t('arrived')}</p>
  if (!declines) return null
  return <>
    <Button type="button" size="sm" variant="outline" disabled={busy || working !== null}
      onClick={e => void submit(e.currentTarget)}>{t('decline')}</Button>
    {threadId === null ? <p className="w-full text-xs text-muted-foreground">{t('noConversation')}</p>
      : <Button ref={why} type="button" size="sm" variant="ghost" disabled={busy || working !== null}
        onClick={() => { setAsked(true); setOpen(true) }}>{t('declineWhy')}</Button>}
  </>
}
