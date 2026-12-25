// One job: one check's reported and confirmed result, as the task page and the recheck card draw it.

import { taskLabel } from '@/api/task-label'
import { useId, useState } from 'react'
import { type CheckResult, hollow } from '@/api/runs'
import { useMessages } from '@/i18n'
import { TextWithPaths } from './file-path'
import { tasksMessages } from './tasks-messages'
import { WitnessLine } from './witness-line'

const OUTCOME_KEYS = {
  passed: 'outcomePassed', failed: 'outcomeFailed', timed_out: 'outcomeTimedOut',
  inconclusive: 'outcomeInconclusive', not_run: 'outcomeNotRun',
} as const

/** `reported` is false where no executor reported the check, as on a recheck: the row then draws only Core's own run. */
export function CheckRow({ check, reported: reportedByExecutor = true, showHeadRange = false }: {
  check: CheckResult; reported?: boolean; showHeadRange?: boolean
}) {
  const t = useMessages(tasksMessages)
  // Core marks the check Shadows runs itself: it has no command and nothing an executor reported.
  const own = check.by_shadows
  const reported = reportedByExecutor && !own
  const title = own ? t('checkContract') : check.id
  const [open, setOpen] = useState(false)
  const outputId = useId()
  // Its command ended well and tested nothing: Core keeps the outcome and says so beside it.
  const idle = check.outcome === 'passed' && check.proved_nothing === true
  const outcome = (value: string | null | undefined) => {
    if (value == null) return t('outcomePending')
    return value in OUTCOME_KEYS ? t(OUTCOME_KEYS[value as keyof typeof OUTCOME_KEYS]) : value.replaceAll('_', ' ')
  }
  return <li className="space-y-2 rounded-lg border border-border p-3">
    <div className="flex flex-wrap items-center gap-2">
      <h4 className="font-semibold" dir={own ? undefined : 'ltr'}>{taskLabel(check.for_task)} · {title}</h4>
      {reported && check.matches === false && <span className="rounded bg-warning/15 px-2 py-0.5 text-xs text-warning">{t('checkMismatch')}</span>}
    </div>
    {!own && <p dir="ltr" className="break-words font-mono text-xs">{check.run.join(' ')}</p>}
    <div className="flex flex-wrap gap-x-5 gap-y-1 text-xs">
      {reported && <span>{t('checkReported', { value: outcome(check.reported) })}</span>}
      <span className={check.outcome === 'passed' && !idle ? 'text-success' : check.outcome != null ? 'text-warning' : 'text-muted-foreground'}>
        {t('checkConfirmed', { value: hollow(check) ? t('outcomeHollow') : idle ? t('outcomeNoTest') : outcome(check.outcome) })}
      </span>
      {check.exit_code != null && <span>{t('checkExitCode', { code: check.exit_code })}</span>}
    </div>
    <WitnessLine check={check} />
    {reported && check.reported_note != null &&<p dir="auto" className="whitespace-pre-wrap break-words text-xs text-muted-foreground">{check.reported_note}</p>}
    {check.checked_commit === 'another' && <p className="text-xs text-warning">{t('checkOtherCommit')}</p>}
    {check.folder != null && <p className="break-all text-xs text-muted-foreground">{t('checkFolder', { folder: check.folder })}</p>}
    {showHeadRange ? <HeadRange before={check.head_before} after={check.head_after} /> : <>
      {check.head_before != null && <p dir="ltr" className="break-all font-mono text-xs text-muted-foreground">{t('checkHeadBefore', { sha: check.head_before })}</p>}
      {check.head_after != null && <p dir="ltr" className="break-all font-mono text-xs text-muted-foreground">{t('checkHeadAfter', { sha: check.head_after })}</p>}
    </>}
    {check.output != null && <div>
      <button type="button" aria-expanded={open} aria-controls={outputId}
        aria-label={t(open ? 'checkHideOutputFor' : 'checkShowOutputFor', { task: taskLabel(check.for_task), title })} onClick={() => setOpen(!open)}
        className="cursor-pointer text-xs text-accent-line underline underline-offset-2">{open ? t('checkHideOutput') : t('checkShowOutput')}</button>
      {open && <div id={outputId} className="mt-2">
        {check.truncated && <p className="text-xs text-warning">{t('checkTruncated')}</p>}
        <pre aria-label={t('checkOutputLabel')} dir="auto" className="max-h-80 overflow-auto whitespace-pre-wrap break-words rounded bg-muted/40 p-3 text-xs">{check.output ? <TextWithPaths text={check.output} /> : t('checkEmptyOutput')}</pre>
      </div>}
    </div>}
  </li>
}

function HeadRange({ before, after }: { before?: string | null; after?: string | null }) {
  const t = useMessages(tasksMessages)
  const head = after ?? before
  if (head == null) return null
  const moved = before != null && after != null && before !== after
  return <p dir="ltr" className="break-all font-mono text-xs text-muted-foreground"
    title={moved ? `${before} → ${after}` : head}>{t('checkHead', { sha: moved ? `${before.slice(0, 7)} → ${after.slice(0, 7)}` : head.slice(0, 7) })}</p>
}
