// One job: the question before a task is marked done over checks that do not all speak for it.

import { type RefObject, useId } from 'react'
import { ApiError } from '@/api/error'
import { Input } from '@/components/ui/input'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { actionMessages } from './action-messages'
import { DecisionDialog } from './decision-dialog'
import type { useDone } from './use-done'

/** Core's refusals of a done mark that came without a reason. */
const WANTS_REASON = ['checks_not_passed', 'checks_not_confirmed', 'checks_proved_nothing']

export function DoneDialog({ done, takeIn, verdict, against, home, onClose }: {
  done: ReturnType<typeof useDone>
  /** Whether the files are to come in after it; null while nothing is asked. */
  takeIn: boolean | null
  /** The page's own sentence about what its checks came to. */
  verdict: string
  /** A check failed, or passed and proved nothing: Core takes no mark over that without a reason. */
  against: boolean
  home: RefObject<HTMLElement | null>
  onClose: () => void
}) {
  const t = useMessages(actionMessages)
  const field = useId()
  const must = against || (done.error instanceof ApiError && done.error.problem.kind === 'daemon' && WANTS_REASON.includes(done.error.problem.code))
  return (
    <DecisionDialog open={takeIn !== null} title={t('doneTitle')} about={verdict} home={home}
      confirm={t('doneNow')} confirming={t('marking')} pending={done.pending} blocked={must && done.why.text.trim() === ''}
      onConfirm={() => done.press(takeIn === true)} onClose={onClose}>
      <div className="space-y-1.5">
        <label htmlFor={field} className="block font-medium">{t(must ? 'doneWhyMust' : 'doneWhy')}</label>
        <Input id={field} dir="auto" aria-required={must} value={done.why.text} readOnly={done.pending} onChange={event => done.why.write(event.target.value)} />
      </div>
      <p className="text-muted-foreground">{t('doneAbout')}</p>
      {done.error !== null && <ErrorLine error={done.error} />}
    </DecisionDialog>
  )
}
