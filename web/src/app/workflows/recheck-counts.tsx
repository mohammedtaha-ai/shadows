// One job: how a recheck batch's checks ended, every way of ending counted.

import { Fragment } from 'react'
import type { LastRecheck } from '@/api/runs'
import { useMessages } from '@/i18n'
import { workflowsMessages } from './messages'

const COUNTS = [
  ['passed', 'countPassed', undefined],
  ['proved_nothing', 'countNoTest', 'text-warning'],
  ['failed', 'countFailed', 'text-destructive'],
  ['timed_out', 'countTimedOut', 'text-warning'],
  ['inconclusive', 'countInconclusive', 'text-warning'],
  ['not_run', 'countNotRun', undefined],
  ['unfinished', 'countLeft', undefined],
] as const satisfies readonly (readonly [keyof LastRecheck['counts'], keyof typeof workflowsMessages.en, string | undefined])[]

/** Passed always shows; any other ending shows when a check had it, so none is left out in silence. */
export function RecheckCounts({ counts }: { counts: LastRecheck['counts'] }) {
  const t = useMessages(workflowsMessages)
  return COUNTS.filter(([kind]) => kind === 'passed' || counts[kind] > 0).map(([kind, words, tone], index) => (
    <Fragment key={kind}>{index > 0 && ' · '}<span className={tone}>{t(words, { n: counts[kind] })}</span></Fragment>
  ))
}
