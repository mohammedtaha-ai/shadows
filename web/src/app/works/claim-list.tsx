// One job: agreed lines and checks, each with how far it is proven and what that rests on.

import { ChevronDown, CircleAlert, CircleCheck, CircleDashed, CircleHelp, CircleX, LoaderCircle, RotateCcw } from 'lucide-react'
import type { ReactNode } from 'react'
import { taskLabel } from '@/api/task-label'
import { Ltr, useMessages } from '@/i18n'
import { TextWithPaths } from '../file-path'
import { useMoment } from '../moment'
import { Sentence } from '../sentence'
import { type Look, TONE_CLASS } from '../task-state'
import { LookIcon } from '../task-state-mark'
import { WitnessLine } from '../witness-line'
import type { CheckRow, Claim, Proof } from './evidence'
import { reviewMessages } from './review-messages'

const PROOF_LOOK: Record<Proof, Look> = {
  failed: { icon: CircleX, tone: 'bad' },
  proved_nothing: { icon: CircleAlert, tone: 'attention' },
  not_run: { icon: CircleDashed, tone: 'attention' },
  no_check: { icon: CircleHelp, tone: 'attention' },
  running: { icon: LoaderCircle, tone: 'active' },
  older_files: { icon: RotateCcw, tone: 'attention' },
  beside: { icon: CircleDashed, tone: 'quiet' },
  proven: { icon: CircleCheck, tone: 'good' },
}

/** One thing the page says, with its state in a word; `children` are what it rests on. */
export function Line({ look, text, word, children }: { look: Look; text: ReactNode; word?: string; children?: ReactNode }) {
  return (
    <li className="flex items-start gap-2.5 px-3 py-2">
      <LookIcon look={look} className="mt-0.5 size-4" />
      <div className="min-w-0 flex-1 space-y-1">
        <p className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-0.5 text-sm">
          <bdi className="min-w-0 break-words">{text}</bdi>
          {word !== undefined && <span className={`text-xs ${TONE_CLASS[look.tone].text}`}>{word}</span>}
        </p>
        {children}
      </div>
    </li>
  )
}

export function Lines({ children }: { children: ReactNode }) {
  return <ul className="divide-y divide-border/70 rounded-xl border border-border bg-card">{children}</ul>
}

export function ClaimLine({ claim, task }: { claim: Claim; task: number | null }) {
  const t = useMessages(reviewMessages)
  const row = claim.rows[0]
  const text = claim.text ?? (row?.by_shadows ? t('contractCheck')
    : row !== undefined && row.for_task !== task ? <Sentence text={t('checkOfTask')} values={{ task: taskLabel(row.for_task) }} /> : t('checkOf'))
  return (
    <Line look={PROOF_LOOK[claim.proof]} text={text} word={t(`proof_${claim.proof}`)}>
      {claim.rows.map(check => <div key={`${check.for_task}-${check.id}`} className="space-y-1">
        <CheckFacts check={check} />
        <WitnessLine check={check} />
      </div>)}
      {claim.missing.length > 0 && <p className="text-xs text-muted-foreground"><Sentence text={t('noRow')} values={{ checks: claim.missing.join(', ') }} /></p>}
    </Line>
  )
}

/** The check a claim rests on: its command, the version it ran at, when, and what it printed. */
function CheckFacts({ check }: { check: CheckRow }) {
  const t = useMessages(reviewMessages)
  const moment = useMoment()
  const commit = check.head_after ?? check.head_before
  const facts = (
    <span className="inline-flex min-w-0 flex-wrap items-baseline gap-x-2 gap-y-0.5 text-xs text-muted-foreground">
      {check.by_shadows ? <span>{t('ownCheck')}</span> : <bdi dir="ltr" className="font-mono break-all text-foreground/90">{check.run.join(' ')}</bdi>}
      {commit != null && <span><Sentence text={t('at')} values={{ commit: commit.slice(0, 7) }} /></span>}
      {check.together === true && <span>{t('together')}</span>}
      {check.finished_at != null && <span>{moment(check.finished_at)}</span>}
      {check.outcome === 'timed_out' ? <span>{t('timedOut')}</span>
        : check.exit_code != null && check.exit_code !== 0 && <span><Sentence text={t('exit')} values={{ code: check.exit_code }} /></span>}
    </span>
  )
  if (check.output == null) return <div>{facts}</div>
  return (
    <details className="group">
      <summary className="flex w-fit max-w-full cursor-pointer list-none flex-wrap items-baseline gap-x-2 rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-ring [&::-webkit-details-marker]:hidden">
        {facts}
        <span className="inline-flex items-center gap-0.5 text-xs underline underline-offset-2">{t('output')}
          <ChevronDown aria-hidden className="size-3 group-open:rotate-180" /></span>
      </summary>
      {check.truncated && <p className="mt-1.5 text-xs text-muted-foreground">{t('outputCut')}</p>}
      {check.output === '' ? <p className="mt-1.5 text-xs text-muted-foreground">{t('outputEmpty')}</p>
        : <pre dir="ltr" tabIndex={0} aria-label={t('output')} className="mt-1.5 max-h-72 overflow-auto rounded-md bg-muted/50 p-2.5 text-start text-xs break-words whitespace-pre-wrap outline-none focus-visible:ring-2 focus-visible:ring-ring">
          <Ltr><TextWithPaths text={check.output} /></Ltr></pre>}
    </details>
  )
}
