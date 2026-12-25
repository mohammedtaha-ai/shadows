// One job: the field of a card whose words go to its conversation, with its two buttons.

import { useEffect, useId, useRef } from 'react'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import type { CardMessage } from './card-message'
import { declineMessages } from './decline-messages'
import { ErrorLine } from './error-line'

export function CardMessageForm({ message, label, hint, note, submit, dismiss, busy, opened, canSubmit, onSubmit, onDismiss }: {
  message: CardMessage
  /** What the field is for. */
  label: string
  hint: string
  /** What becomes of the words, said before they are sent. */
  note: string
  submit: string
  dismiss: string
  busy: boolean
  /** The person has just asked for the field: the keyboard goes there. */
  opened: boolean
  canSubmit: boolean
  onSubmit: (pressed: HTMLElement) => void
  onDismiss: () => void
}) {
  const t = useMessages(declineMessages)
  const field = useRef<HTMLTextAreaElement>(null)
  const button = useRef<HTMLButtonElement>(null)
  const fieldId = useId()
  const described = useId()
  useEffect(() => { if (opened) field.current?.focus() }, [opened])
  const press = () => { if (canSubmit && !busy && button.current !== null) onSubmit(button.current) }
  return (
    <div className="w-full space-y-2">
      <label htmlFor={fieldId} className="block text-xs font-medium text-foreground">{label}</label>
      <textarea ref={field} id={fieldId} dir="auto" rows={3} aria-describedby={described} placeholder={hint}
        value={message.text} readOnly={busy} onChange={e => message.setText(e.target.value)}
        onKeyDown={e => {
          if (e.nativeEvent.isComposing) return
          if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
            e.preventDefault()
            press()
          } else if (e.key === 'Escape' && !busy && message.text === '') {
            e.preventDefault()
            onDismiss()
          }
        }}
        className="block w-full resize-y rounded-lg border border-input bg-input-background px-2.5 py-1.5 text-sm text-foreground placeholder:text-muted-foreground" />
      <p id={described} className="text-xs text-muted-foreground">{note}</p>
      {!message.kept && message.text !== '' && <p role="status" className="text-xs text-muted-foreground">{t('wordsNotKept')}</p>}
      {message.error !== null && !message.sending && <ErrorLine error={message.error} />}
      <div className="flex flex-wrap gap-2">
        <Button ref={button} type="button" size="sm" variant="outline" disabled={busy || !canSubmit} onClick={press}
          className="h-auto min-h-7 max-w-full shrink py-1 text-start whitespace-normal">{submit}</Button>
        <Button type="button" size="sm" variant="ghost" disabled={busy} onClick={onDismiss}>{dismiss}</Button>
      </div>
    </div>
  )
}
