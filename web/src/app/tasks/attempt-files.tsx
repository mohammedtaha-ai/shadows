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
      const n = save.files.length
      const count = n + (n === 1 ? ' file' : ' files')
      const left = save.files.every(file => file.state === 'left')
      const label = save.restored_at ? count + ' put back' : save.skipped ? count + ' kept aside'
        : left ? count + ' left in folder' : 'Saved: ' + count
      return <div className="flex flex-wrap items-baseline gap-x-3" key={item.id}>
        <button type="button" className="font-medium text-accent-line hover:underline"
          onClick={() => onOpen(item.id)}>Attempt {item.number} · {label}</button>
        {!save.restored_at && !save.skipped && !left && <span className="text-muted-foreground">
          {item.id === attempts[0]?.id
            ? 'Restore on the next start of T' + item.task + ' if there are no conflicts.'
            : 'Available for this task.'}
        </span>}
      </div>
    })}
  </div>
}

const labels = { added: 'New', modified: 'Modified', deleted: 'Deleted' }
const actions = { create: 'Create', modify: 'Modify', delete: 'Delete', read: 'Read' }

function Evidence({ data, attempt }: { data: AttemptChanges; attempt: Attempt }) {
  const running = attempt.state === 'running'
  const source = {
    folder: 'In the project folder now', commit: 'In commit ' + attempt.commit,
    saved: 'Saved', left: 'Left in the folder: saving failed', none: 'No changes recorded',
  }[data.source]
  const observed = new Set(data.files.map(file => file.path))
  const pending = data.declared.filter(file => !observed.has(file.path))
  return <>
    <p className="break-all text-muted-foreground">{source}</p>
    <p className="break-words">Allowed writes · <bdi dir="ltr" className="font-mono">{data.writes.join(', ') || 'None'}</bdi></p>
    {attempt.saved?.skipped && <p>Read a saved file with <code dir="ltr" className="break-all">git show refs/shadows/saved/{attempt.id}:./&lt;path&gt;</code></p>}
    {running && !data.files.length && <p>No changes yet</p>}
    <ul className="divide-y divide-border">
      {data.files.map(file => <li key={file.path} className="flex flex-wrap items-baseline gap-x-3 py-1.5">
        <span className="w-24 font-medium">{labels[file.change]}</span>
        <bdi dir="ltr" className="break-all font-mono">{file.path}</bdi>
        {!file.declared && <span className="text-warning">Not in the task's contract</span>}
        {file.state === 'kept' && <span>Kept in the folder</span>}
        {file.state === 'failed' && <span>Cleanup failed</span>}
        {file.changed_since && <span className="text-warning">Changed since, source unknown</span>}
      </li>)}
      {pending.map(file => <li key={file.path} className="flex flex-wrap items-baseline gap-x-3 py-1.5 text-muted-foreground">
        <span className="w-24">{data.more ? 'Declared' : running ? 'Not started' : 'Not changed'}</span>
        <bdi dir="ltr" className="break-all font-mono">{file.path}</bdi>
        <span>{actions[file.action]}</span>
      </li>)}
    </ul>
    {data.more > 0 && <p>{data.more} more changed files not shown.</p>}
  </>
}

export function AttemptFiles({ attempt, attempts, select }: {
  attempt: Attempt
  attempts: Attempt[]
  select: (id: string | null) => void
}) {
  const changes = useQuery(attemptChangesQuery(attempt.id, attempt.state === 'running'))
  return <section aria-label="Attempt files" className="max-h-64 space-y-2 overflow-auto border-b border-border px-6 py-3 text-xs">
    <div className="flex items-center justify-between gap-2">
      <h2 className="text-sm font-semibold">Files</h2>
      {attempts.length > 1 && <select aria-label="Run attempt" value={attempt.id}
        className="rounded border border-border bg-background px-2 py-1"
        onChange={event => select(event.target.value === attempts[0].id ? null : event.target.value)}>
        {attempts.map(item => <option key={item.id} value={item.id}>Attempt {item.number} · {item.state}</option>)}
      </select>}
    </div>
    {changes.isPending && <p role="status">Reading files…</p>}
    {changes.error && <ErrorLine error={changes.error} />}
    {changes.data && <Evidence data={changes.data} attempt={attempt} />}
  </section>
}
