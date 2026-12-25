// One job: what to know of a committed task before it is marked done.

import type { ReactNode } from 'react'
import type { Attempt, Confirmation } from '@/api/runs'
import { useMessages } from '@/i18n'
import { proofMessages } from '../proof-messages'
import { NotVerified } from '../work-facts'
import { resultTone, useConfirmationWords } from './confirmation-words'

/** The checks' result always; the rest only where there is something to weigh, named in full in the report. */
export function BeforeDone({ attempt: { not_verified, range }, confirmation, onReport }: {
  attempt: Attempt; confirmation: Confirmation | null; onReport: () => void
}) {
  const t = useMessages(proofMessages)
  const words = useConfirmationWords()
  const result = confirmation === null ? null : words(confirmation)
  const unverified = not_verified ?? []
  const deleted = range?.changed_tests.filter(test => test.change === 'deleted').length ?? 0
  const changed = (range?.changed_tests.length ?? 0) - deleted
  const others = range == null ? 0 : range.commits.length + range.more_commits
  const outside = range?.commits.filter(commit => commit.outside.length > 0).length ?? 0
  const weigh: ReactNode[] = [
    unverified.length > 0 && <div key="unverified">{t('notVerified')}<NotVerified lines={unverified} /></div>,
    deleted > 0 && <p key="deleted">{t('testsDeleted', { n: deleted })}</p>,
    changed > 0 && <p key="changed">{t('testsChanged', { n: changed })}</p>,
    others > 0 && <p key="others">{outside === 0 ? t('otherCommits', { n: others }) : t('otherCommitsOutside', { n: others, m: outside })}</p>,
    range?.whole === false && <p key="gone">{t('startGone')}</p>,
  ].filter(note => note !== false)
  if (result === null && weigh.length === 0) return null
  return (
    <section data-before-done aria-label={t('beforeDone')} className="mt-3 max-w-2xl space-y-1.5 rounded-xl border border-border bg-card px-4 py-3 text-xs">
      <h2 className="font-semibold">{t('beforeDone')}</h2>
      {result !== null && <p className={resultTone(result)}>
        {confirmation?.state === 'none' ? t('checksNone') : t('checksLine', { result: result.words })}
      </p>}
      {weigh}
      {weigh.length > 0 && <button type="button" onClick={onReport}
        className="cursor-pointer rounded text-accent-line underline underline-offset-2 outline-none focus-visible:ring-2 focus-visible:ring-ring">{t('readIt')}</button>}
    </section>
  )
}
