// One job: what the record says of a result: against it first, then for it, then what only the agent says.

import { CircleAlert, CircleDashed, FileWarning } from 'lucide-react'
import type { ReactNode } from 'react'
import { useMessages } from '@/i18n'
import type { Look } from '../task-state'
import { ClaimLine, Line, Lines } from './claim-list'
import { heldMessages } from './held-messages'
import { PathList } from './name-list'
import { reviewMessages } from './review-messages'
import type { WorkProofs } from './use-proofs'
import { whereMessages } from './where-messages'

const ATTENTION: Look = { icon: CircleAlert, tone: 'attention' }
const FILES: Look = { icon: FileWarning, tone: 'attention' }

export function Findings({ record, task, prefix }: {
  record: WorkProofs
  /** Null for a work that came from a conversation: nothing was agreed for it. */
  task: number | null
  prefix: string
}) {
  const t = useMessages(reviewMessages)
  const words = useMessages(heldMessages)
  const where = useMessages(whereMessages)
  const { claims, outside, changedTests, editedSince, leftOut, unseen, elsewhere, notVerified, beyondUnread } = record
  const open = claims.filter(claim => claim.proof !== 'proven')
  const proven = claims.filter(claim => claim.proof === 'proven')
  const names = (paths: readonly string[], from?: string) => <PathList label={words('filesLabel')} prefix={from} paths={paths} shown={4} />
  return (
    <>
      {(open.length > 0 || outside.length > 0 || changedTests.length > 0 || editedSince.length > 0 || leftOut.length > 0 || unseen.length > 0 || elsewhere.length > 0 || beyondUnread) && <Part title={t('first')}>
        <Lines>
          {open.map(claim => <ClaimLine key={claim.key} claim={claim} task={task} />)}
          {editedSince.length > 0 && <Line look={ATTENTION} text={t('editedSince')}>{names(editedSince, prefix)}</Line>}
          {leftOut.length > 0 && <Line look={FILES} text={t('leftOut')}>{names(leftOut, prefix)}</Line>}
          {unseen.length > 0 && <Line look={ATTENTION} text={where('unseen')}>{names(unseen)}</Line>}
          {elsewhere.length > 0 && <Line look={FILES} text={where('wroteOutside')}>{names(elsewhere)}</Line>}
          {outside.length > 0 && <Line look={FILES} text={t('outside')}>{names(outside)}</Line>}
          {changedTests.length > 0 && <Line look={FILES} text={t('changedTests')}>{names(changedTests)}</Line>}
          {beyondUnread && <Line look={ATTENTION} text={t('unreadBeyond')} />}
        </Lines>
      </Part>}
      {proven.length > 0 && <Part title={t('provenList')}>
        <Lines>{proven.map(claim => <ClaimLine key={claim.key} claim={claim} task={task} />)}</Lines>
      </Part>}
      {notVerified !== undefined && <Part title={t('unsaid')}>
        {notVerified === null || notVerified.length === 0
          ? <p className="text-sm text-muted-foreground">{t(notVerified === null ? 'neverAsked' : 'saidNothing')}</p>
          : <Lines>{notVerified.map(line => <Line key={line} look={{ icon: CircleDashed, tone: 'quiet' }} text={line} />)}</Lines>}
      </Part>}
    </>
  )
}

function Part({ title, children }: { title: string; children: ReactNode }) {
  return <section aria-label={title} className="space-y-2"><h2 className="text-sm font-semibold">{title}</h2>{children}</section>
}
