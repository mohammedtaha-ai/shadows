// One job: why the task's last try did not finish, and what it left behind.

import { useQuery } from '@tanstack/react-query'
import { harnessesQuery } from '@/api/harnesses'
import { type Attempt, attemptFinishing, setAsideOf, type TaskRun } from '@/api/runs'
import { type Operation, operationsQuery } from '@/api/threads'
import { useMessages } from '@/i18n'
import { StopNote, type StoppedBy } from '../conversation'
import { tasksMessages } from '../tasks-messages'
import { useFileCount } from './file-count'

/** The attempt says that it failed; its turn, where there was one, says of what. */
function stoppedBy(attempt: Attempt, turn: Operation | undefined): StoppedBy {
  if (attempt.state === 'interrupted') return 'restart'
  return turn?.status_kind === 'Completed' ? 'no_commit' : turn?.stop_cause ?? 'other'
}

/** Draws nothing for a try that goes on, was stopped by the person or ended with a commit. */
export function AttemptEnd({ run }: { run: TaskRun }) {
  const { latest } = run
  if (run.done || latest === null || (latest.state !== 'failed' && latest.state !== 'interrupted')) return null
  return <EndNote attempt={latest} next={run.start.allowed} settled={!attemptFinishing(run)}
    named={setAsideOf(run)?.attempt_id === latest.id} />
}

function EndNote({ attempt, next, settled, named }: {
  attempt: Attempt
  next: boolean
  /** What it left has been put away: only then is it known. */
  settled: boolean
  /** The files it left aside are named under this note, with their way back (Aside). */
  named: boolean
}) {
  const turns = useQuery({ ...operationsQuery(attempt.thread_id), enabled: attempt.operation_id !== null })
  const harnesses = useQuery(harnessesQuery)
  // Until the turn is read, a guess would change under the reader.
  if (attempt.operation_id !== null && turns.data === undefined && turns.error === null) return null
  const turn = turns.data?.find(one => one.id === attempt.operation_id)
  const by = stoppedBy(attempt, turn)
  return (
    <div className="mt-3 max-w-2xl">
      <StopNote of="task" by={by} limit={turn?.limit ?? null} harness={attempt.harness}
        label={harnesses.data?.find(known => known.kind === attempt.harness)?.label ?? attempt.harness} next={next}
        left={settled && <Kept saved={attempt.saved} named={named} />}
        // Core's own words for these two are nobody's reason; the title says them.
        original={by === 'no_commit' || by === 'restart' ? '' : attempt.reason ?? ''} />
    </div>
  )
}

function Kept({ saved, named }: { saved: Attempt['saved']; named: boolean }) {
  const t = useMessages(tasksMessages)
  const fileCount = useFileCount()
  const left = saved?.files.filter(file => file.state === 'left').length ?? 0
  const maybeYours = saved?.files.filter(file => file.state === 'unproven').length ?? 0
  const aside = (saved?.files.length ?? 0) - left - maybeYours
  return <>
    {/* Once back, they are aside no more, and no try takes them up. */}
    {aside > 0 && !named && saved?.restored_at == null && <p className="text-muted-foreground">{t('keptAside', { count: fileCount(aside) })}</p>}
    {left > 0 && <p className="text-muted-foreground">{t('keptInFolderAll', { count: fileCount(left) })}</p>}
    {maybeYours > 0 && <p className="text-muted-foreground">{t('keptMaybeYours', { count: fileCount(maybeYours) })}</p>}
    {aside + left + maybeYours === 0 && <p className="text-muted-foreground">{t('keptNothing')}</p>}
  </>
}
