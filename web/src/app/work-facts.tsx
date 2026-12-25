// One job: what an executor's commit does not show by itself: what it did not verify, the other commits
// that came with it, the earlier tests it changed.

import { TriangleAlert } from 'lucide-react'
import type { ReactNode } from 'react'
import type { AttemptRange } from '@/api/runs'
import { useMessages } from '@/i18n'
import { proofMessages } from './proof-messages'

/** Both are null for a report accepted before Shadows asked: not known is said, never taken for nothing.
 * `brief` leaves out both that and "nothing", where the full report is a press away. */
export function WorkFacts({ notVerified, range, brief = false }: {
  notVerified: readonly string[] | null; range: AttemptRange | null; brief?: boolean
}) {
  const t = useMessages(proofMessages)
  const quiet = (words: string) => brief ? null : <p className="text-xs text-muted-foreground">{words}</p>
  if (notVerified === null && range === null) return quiet(t('notAsked'))
  return <>
    {notVerified !== null && (notVerified.length === 0 ? quiet(t('notVerifiedNone'))
      : <Facts heading={t('notVerifiedHeading')}>
        <NotVerified lines={notVerified} />
      </Facts>)}
    {range !== null && (range.whole && range.commits.length + range.more_commits + range.changed_tests.length === 0
      ? quiet(t('alsoNone')) : <Range range={range} />)}
  </>
}

/** The executor's own lines, as it wrote them. The marks keep the page's side whatever language a line is in. */
export function NotVerified({ lines }: { lines: readonly string[] }) {
  return <ul className="list-disc space-y-0.5 ps-5 marker:text-warning">
    {lines.map((line, index) => <li key={index} className="whitespace-pre-wrap break-words"><bdi>{line}</bdi></li>)}
  </ul>
}

function Facts({ heading, children }: { heading: string; children: ReactNode }) {
  return <section aria-label={heading} className="space-y-1.5 text-sm">
    <h3 className="flex items-center gap-1.5 text-xs font-semibold text-warning">
      <TriangleAlert aria-hidden className="size-3.5 shrink-0" />{heading}
    </h3>
    {children}
  </section>
}

function Range({ range: { commits, more_commits: more, changed_tests: tests, whole } }: { range: AttemptRange }) {
  const t = useMessages(proofMessages)
  return <Facts heading={t('alsoHeading')}>
    {!whole && <p>{t('startGone')}</p>}
    {tests.length > 0 && <div>
      <h4 className="text-xs text-muted-foreground">{t('testsHeading')}</h4>
      <ul className="text-xs">
        {tests.map(({ path, change }) => <li key={path}>
          <bdi dir="ltr" className="break-all font-mono">{path}</bdi>{' · '}{t(change === 'deleted' ? 'testDeleted' : 'testChanged')}
        </li>)}
      </ul>
    </div>}
    {commits.length + more > 0 && <div>
      <h4 className="text-xs text-muted-foreground">{t('commitsHeading')} · {t('commitsAbout')}</h4>
      <ul className="text-xs">
        {commits.map(({ commit, outside, more_outside: hidden }) => <li key={commit}>
          <bdi dir="ltr" className="font-mono" title={commit}>{commit.slice(0, 7)}</bdi>{' · '}
          {outside.length === 0 ? t('commitInside') : <>
            {t('commitOutside')}
            <ul className="ps-5">
              {outside.map(path => <li key={path}><bdi dir="ltr" className="break-all font-mono">{path}</bdi></li>)}
              {hidden > 0 && <li>{t('andMore', { n: hidden })}</li>}
            </ul>
          </>}
        </li>)}
        {more > 0 && <li>{t('andMore', { n: more })}</li>}
      </ul>
    </div>}
  </Facts>
}
