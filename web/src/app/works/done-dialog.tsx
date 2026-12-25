// One job: the question before a task is marked done over checks that do not all speak for it.

import { type RefObject, useId } from 'react'
import { Input } from '@/components/ui/input'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { actionMessages } from './action-messages'
import { DecisionDialog } from './decision-dialog'
import type { useDone } from './use-done'

export function DoneDialog({ done, takeIn, verdict, home, onClose }: {
  done: ReturnType<typeof useDone>
  /** Whether the files are to come in after it; null while nothing is asked. */
  takeIn: boolean | null
  /** The page's own sentence about what its checks came to. */
  verdict: string
  home: RefObject<HTMLElement | null>
  onClose: () => void
}) {
  const t = useMessages(actionMessages)
  const field = useId()
  return (
    <DecisionDialog open={takeIn !== null} title={t('doneTitle')} about={verdict} home={home}
      confirm={t('doneNow')} confirming={t('marking')} pending={done.pending}
      onConfirm={() => done.press(takeIn === true)} onClose={onClose}>
      <div className="space-y-1.5">
        <label htmlFor={field} className="block font-medium">{t('doneWhy')}</label>
        <Input id={field} dir="auto" value={done.why.text} readOnly={done.pending} onChange={event => done.why.write(event.target.value)} />
      </div>
      <p className="text-muted-foreground">{t('doneAbout')}</p>
      {done.error !== null && <ErrorLine error={done.error} />}
    </DecisionDialog>
  )
}
