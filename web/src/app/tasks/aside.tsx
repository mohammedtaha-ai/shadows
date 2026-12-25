// One job: the files of a task that lie outside the person's folder: which, since when, and their way back.

import { useMutation, useQueryClient } from '@tanstack/react-query'
import { invalidateRuns, putBackSaved, refusedByClash, setAsideOf, type TaskRun } from '@/api/runs'
import { PathList } from '@/app/works'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { useMoment } from '../moment'
import { tasksMessages } from '../tasks-messages'
import { CLASH_KEYS } from './clash-words'
import { useFileCount } from './file-count'
import { ReadSaved } from './read-saved'

/** The pressed button goes with the files: the keyboard goes to what became of them. */
function takeFocus(node: HTMLElement | null) {
  if (document.activeElement === document.body) node?.focus()
}

/** Said for a done task too: nothing else would bring them back then. */
export function Aside({ run, busy }: { run: TaskRun; busy: boolean }) {
  const t = useMessages(tasksMessages)
  const moment = useMoment()
  const fileCount = useFileCount()
  const queryClient = useQueryClient()
  const back = useMutation({ mutationFn: putBackSaved, onSettled: () => { invalidateRuns(queryClient) } })
  const aside = setAsideOf(run)
  if (aside === null) return back.isSuccess
    ? <p ref={takeFocus} role="status" tabIndex={-1} className="mt-3 text-sm outline-none">{t('asideBack')}</p> : null
  // A refused Start names the same files, with the way on without them.
  const named = run.start.code === 'saved_clash'
  return (
    <section aria-label={t('asideLabel')} className="mt-3 max-w-2xl space-y-1.5 text-sm">
      <p>{t('asideSince', { count: fileCount(aside.files.length), when: moment(aside.saved_at) })}</p>
      <PathList label={t('asideLabel')} paths={aside.files} shown={3} />
      {aside.clash.length === 0
        ? <div className="flex flex-wrap items-center gap-2">
          <Button size="sm" variant="outline" disabled={busy || back.isPending} onClick={() => { back.mutate(aside.attempt_id) }}>{t('asidePutBack')}</Button>
          {!run.done && <span className="text-xs text-muted-foreground">{t('asideNext')}</span>}
        </div>
        : <div className="space-y-1 text-xs">
          {!named && <><p>{t('asideClash')}</p>
            <ul className="max-h-28 space-y-1 overflow-y-auto">{aside.clash.map(file => <li key={file.path}>
              <bdi dir="ltr" className="break-all font-mono">{file.path}</bdi> · {t(CLASH_KEYS[file.why])}
            </li>)}</ul></>}
          <ReadSaved attemptId={aside.attempt_id} className="text-muted-foreground" />
        </div>}
      {back.error !== null && !refusedByClash(back.error) && <ErrorLine error={back.error} />}
    </section>
  )
}
