// One job: letting a result in over the checks that did not pass on it: what they said, and the person's reason.

import { useId } from 'react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { useMessages } from '@/i18n'
import { actionMessages } from './action-messages'
import { ChecksNotPassed } from './checks-not-passed'
import type { NotPassed } from './combined-run'

export function Overrule({ over, text, busy, onText, onCheckAgain }: {
  over: NotPassed
  text: string
  busy: boolean
  onText: (text: string) => void
  onCheckAgain: () => void
}) {
  const t = useMessages(actionMessages)
  const field = useId()
  const note = useId()
  return (
    <div className="space-y-3">
      <div className="space-y-1.5">
        <p className="font-medium">{t('overTitle')}</p>
        <ChecksNotPassed {...over} />
        <Button type="button" size="sm" variant="outline" disabled={busy} onClick={onCheckAgain}>{t('overAgain')}</Button>
      </div>
      <div className="space-y-1.5">
        <label htmlFor={field} className="block font-medium">{t('overLabel')}</label>
        <Input id={field} dir="auto" value={text} readOnly={busy} placeholder={t('overHint')} aria-describedby={note} onChange={event => onText(event.target.value)} />
        <p id={note} className="text-xs text-muted-foreground">{t('overNote')}</p>
      </div>
    </div>
  )
}
