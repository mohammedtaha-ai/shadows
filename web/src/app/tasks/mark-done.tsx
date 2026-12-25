// One job: the done mark a person gives here, and the reason they may add once they press it.

import { type FormEvent, useEffect, useRef, useState } from 'react'
import { Button } from '@/components/ui/button'
import { fieldClass } from '@/components/ui/input'
import { useMessages } from '@/i18n'
import { tasksMessages } from '../tasks-messages'

export function MarkDone({ main, busy, onDone }: {
  /** It is the step the page points to. */
  main: boolean
  busy: boolean
  onDone: (reason: string | undefined) => void
}) {
  const t = useMessages(tasksMessages)
  const [asking, setAsking] = useState(false)
  const [reason, setReason] = useState('')
  const field = useRef<HTMLTextAreaElement>(null)
  const opener = useRef<HTMLButtonElement>(null)
  useEffect(() => { if (asking) field.current?.focus() }, [asking])
  const close = () => {
    setAsking(false)
    requestAnimationFrame(() => opener.current?.focus())
  }
  const send = (event?: FormEvent) => {
    event?.preventDefault()
    if (!busy) onDone(reason.trim() || undefined)
  }
  if (!asking) return <Button ref={opener} size="lg" variant={main ? 'default' : 'outline'} disabled={busy} onClick={() => setAsking(true)}>{t('headerMarkDone')}</Button>
  return (
    // On a row of its own, under the buttons it was opened from.
    <form onSubmit={send} className="order-last w-full">
      <div className="max-w-xl space-y-2 rounded-xl border border-border bg-card p-3">
        <label className="block space-y-2 text-sm font-medium">
          <span className="block">{t('completionAsk')}</span>
          <textarea ref={field} aria-label={t('completionLabel')} dir="auto" rows={2} value={reason} readOnly={busy} placeholder={t('completionHint')}
            onChange={event => setReason(event.target.value)} className={`${fieldClass} block resize-y font-normal`}
            onKeyDown={event => {
              if (event.nativeEvent.isComposing) return
              if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) send(event)
              else if (event.key === 'Escape' && !busy) { event.preventDefault(); close() }
            }} />
        </label>
        <div className="flex flex-wrap gap-2">
          <Button type="submit" disabled={busy}>{t('headerMarkDone')}</Button>
          <Button type="button" variant="ghost" disabled={busy} onClick={close}>{t('completionCancel')}</Button>
        </div>
      </div>
    </form>
  )
}
