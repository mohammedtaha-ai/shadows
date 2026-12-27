import { Rich, tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { attemptChangesQuery, type Attempt, type AttemptChanges } from '@/api/runs'
import { ErrorLine } from '../error-line'

export function SavedAttempts({ attempts, onOpen }: {
  attempts: Attempt[]
  onOpen: (id: string) => void
}) {
  const saved = attempts.filter(item => item.saved && item.state !== 'running')
  if (!saved.length) return null
  return <div className="max-h-28 shrink-0 space-y-1 overflow-y-auto border-b border-border px-6 py-2 text-xs">
    {saved.map(item => {
      const save = item.saved!
      const count = save.files.length
      const left = save.files.every(file => file.state === 'left')
      const label = save.restored_at ? tr('tasks.savedPutBack', { count }) : save.skipped ? tr('tasks.savedAside', { count })
        : left ? tr('tasks.savedLeft', { count }) : tr('tasks.savedFiles', { count })
      return <div className="flex flex-wrap items-baseline gap-x-3" key={item.id}>
        <button type="button" className="font-medium text-accent-line hover:underline"
          onClick={() => onOpen(item.id)}>{tr('tasks.attempt', { number: item.number, label })}</button>
        {!save.restored_at && !save.skipped && !left && <span className="text-muted-foreground">
          {item.id === attempts[0]?.id
            ? tr('tasks.restoreNext', { task: item.task })
            : tr('tasks.availableForThisTask')}
        </span>}
      </div>
    })}
  </div>
}

const labels = { added: tr('tasks.fileNew'), modified: tr('tasks.fileModified'), deleted: tr('tasks.fileDeleted') }
const actions = { create: tr('tasks.actCreate'), modify: tr('tasks.actModify'), delete: tr('tasks.actDelete'), read: tr('tasks.actRead') }

function Evidence({ data, attempt }: { data: AttemptChanges; attempt: Attempt }) {
  const running = attempt.state === 'running'
  const source = {
    folder: tr('tasks.inTheProjectFolderNow'), commit: tr('tasks.inCommit', { commit: attempt.commit }),
    saved: tr('tasks.wasSaved'), left: tr('tasks.leftInTheFolderSavingFailed'), none: tr('tasks.noChangesRecorded'),
  }[data.source]
  const observed = new Set(data.files.map(file => file.path))
  const pending = data.declared.filter(file => !observed.has(file.path))
  return <>
    <p className="break-all text-muted-foreground">{source}</p>
    <p className="break-words"><Rich text="tasks.allowedWrites" values={{ writes: data.writes.join(', ') || tr('tasks.none') }} parts={{ bdi: <bdi dir="ltr" className="font-mono" /> }} /></p>
    {attempt.saved?.skipped && <p><Rich text="tasks.readASavedFileWith" values={{ tr: tr('tasks.gitShowRefsShadowsSavedPath', { attemptId: attempt.id }) }} parts={{ code: <code dir="ltr" className="break-all" /> }} /></p>}
    {running && !data.files.length && <p>{tr('tasks.noChangesYet')}</p>}
    <ul className="divide-y divide-border">
      {data.files.map(file => <li key={file.path} className="flex flex-wrap items-baseline gap-x-3 py-1.5">
        <span className="w-24 font-medium">{labels[file.change]}</span>
        <bdi dir="ltr" className="break-all font-mono">{file.path}</bdi>
        {!file.declared && <span className="text-warning">{tr('tasks.notInTheTasksContract')}</span>}
        {file.state === 'kept' && <span>{tr('tasks.keptInTheFolder')}</span>}
        {file.state === 'failed' && <span>{tr('tasks.cleanupFailed')}</span>}
        {file.changed_since && <span className="text-warning">{tr('tasks.changedSinceSourceUnknown')}</span>}
      </li>)}
      {pending.map(file => <li key={file.path} className="flex flex-wrap items-baseline gap-x-3 py-1.5 text-muted-foreground">
        <span className="w-24">{data.more ? tr('tasks.declared') : running ? tr('tasks.notStarted') : tr('tasks.notChanged')}</span>
        <bdi dir="ltr" className="break-all font-mono">{file.path}</bdi>
        <span>{actions[file.action]}</span>
      </li>)}
    </ul>
    {data.more > 0 && <p>{tr('tasks.moreChangedFilesNotShown', { more: data.more })}</p>}
  </>
}

export function AttemptFiles({ attempt, attempts, select }: {
  attempt: Attempt
  attempts: Attempt[]
  select: (id: string | null) => void
}) {
  const changes = useQuery(attemptChangesQuery(attempt.id, attempt.state === 'running'))
  return <section aria-label={tr('tasks.attemptFiles')} className="max-h-64 space-y-2 overflow-auto border-b border-border px-6 py-3 text-xs">
    <div className="flex items-center justify-between gap-2">
      <h2 className="text-sm font-semibold">{tr('tasks.files')}</h2>
      {attempts.length > 1 && <select aria-label={tr('tasks.runAttempt')} value={attempt.id}
        className="rounded border border-border bg-background px-2 py-1"
        onChange={event => select(event.target.value === attempts[0].id ? null : event.target.value)}>
        {attempts.map(item => <option key={item.id} value={item.id}>{tr('tasks.attempt2', { number: item.number, state: item.state })}</option>)}
      </select>}
    </div>
    {changes.isPending && <p role="status">{tr('tasks.readingFiles')}</p>}
    {changes.error && <ErrorLine error={changes.error} />}
    {changes.data && <Evidence data={changes.data} attempt={attempt} />}
  </section>
}
