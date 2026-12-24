import { taskLabel } from '@/api/task-label'
import { useQuery } from '@tanstack/react-query'
import { attemptChangesQuery, type Attempt, type AttemptChanges } from '@/api/runs'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { tasksMessages } from '../tasks-messages'
import { useAttemptState } from './use-task-run'

/** "1 file", "2 files", "5 files" in the chosen language. */
function useFileCount(): (n: number) => string {
  const t = useMessages(tasksMessages)
  return (n) => t(n === 1 ? 'filesOne' : n === 2 ? 'filesTwo' : 'filesMany', { n })
}

export function SavedAttempts({ attempts, onOpen }: {
  attempts: Attempt[]
  onOpen: (id: string) => void
}) {
  const t = useMessages(tasksMessages)
  const fileCount = useFileCount()
  const saved = attempts.filter(item => item.saved && item.state !== 'running')
  if (!saved.length) return null
  return <div className="max-h-28 shrink-0 space-y-1 overflow-y-auto border-b border-border px-6 py-2 text-xs">
    {saved.map(item => {
      const save = item.saved!
      const count = fileCount(save.files.length)
      const left = save.files.every(file => file.state === 'left')
      const label = save.restored_at ? t('savedPutBack', { count }) : save.skipped ? t('savedKeptAside', { count })
        : left ? t('savedLeft', { count }) : t('savedPrefix', { count })
      return <div className="flex flex-wrap items-baseline gap-x-3" key={item.id}>
        <button type="button" className="font-medium text-accent-line hover:underline"
          onClick={() => onOpen(item.id)}>{t('savedAttempt', { n: item.number, label })}</button>
        {!save.restored_at && !save.skipped && !left && <span className="text-muted-foreground">
          {item.id === attempts[0]?.id
            ? t('savedRestoreNext', { task: taskLabel(item.task) })
            : t('savedAvailable')}
        </span>}
      </div>
    })}
  </div>
}

const LABEL_KEYS = { added: 'changeNew', modified: 'changeModified', deleted: 'changeDeleted' } as const
const ACTION_KEYS = { create: 'actionCreate', modify: 'actionModify', delete: 'actionDelete', read: 'actionRead' } as const
const SOURCE_KEYS = {
  folder: 'sourceFolder', saved: 'sourceSaved', left: 'sourceLeft', none: 'sourceNone',
} as const

function Evidence({ data, attempt }: { data: AttemptChanges; attempt: Attempt }) {
  const t = useMessages(tasksMessages)
  const running = attempt.state === 'running'
  const source = data.source === 'commit' ? t('sourceCommit', { commit: attempt.commit ?? '' }) : t(SOURCE_KEYS[data.source])
  const observed = new Set(data.files.map(file => file.path))
  const pending = data.declared.filter(file => !observed.has(file.path))
  return <>
    <p className="break-all text-muted-foreground">{source}</p>
    <p className="break-words">{t('allowedWrites')} · <bdi dir="ltr" className="font-mono">{data.writes.join(', ') || t('none')}</bdi></p>
    {attempt.saved?.skipped && <p>{t('readSaved')} <code dir="ltr" className="break-all">git show refs/shadows/saved/{attempt.id}:./&lt;path&gt;</code></p>}
    {running && !data.files.length && <p>{t('noChangesYet')}</p>}
    <ul className="divide-y divide-border">
      {data.files.map(file => <li key={file.path} className="flex flex-wrap items-baseline gap-x-3 py-1.5">
        <span className="w-24 font-medium">{t(LABEL_KEYS[file.change])}</span>
        <bdi dir="ltr" className="break-all font-mono">{file.path}</bdi>
        {!file.declared && <span className="text-warning">{t('notInContract')}</span>}
        {file.state === 'kept' && <span>{t('keptInFolder')}</span>}
        {file.state === 'failed' && <span>{t('cleanupFailed')}</span>}
        {file.changed_since && <span className="text-warning">{t('changedSince')}</span>}
      </li>)}
      {pending.map(file => <li key={file.path} className="flex flex-wrap items-baseline gap-x-3 py-1.5 text-muted-foreground">
        <span className="w-24">{data.more ? t('declared') : running ? t('notStarted') : t('notChanged')}</span>
        <bdi dir="ltr" className="break-all font-mono">{file.path}</bdi>
        <span>{t(ACTION_KEYS[file.action])}</span>
      </li>)}
    </ul>
    {data.more > 0 && <p>{t('moreChanged', { n: data.more })}</p>}
  </>
}

export function AttemptFiles({ attempt, attempts, select }: {
  attempt: Attempt
  attempts: Attempt[]
  select: (id: string | null) => void
}) {
  const t = useMessages(tasksMessages)
  const stateWord = useAttemptState()
  const changes = useQuery(attemptChangesQuery(attempt.id, attempt.state === 'running'))
  return <section aria-label={t('attemptFilesLabel')} className="max-h-64 space-y-2 overflow-auto border-b border-border px-6 py-3 text-xs">
    <div className="flex items-center justify-between gap-2">
      <h2 className="text-sm font-semibold">{t('filesHeading')}</h2>
      {attempts.length > 1 && <select aria-label={t('runAttemptLabel')} value={attempt.id}
        className="rounded border border-border bg-background px-2 py-1"
        onChange={event => select(event.target.value === attempts[0].id ? null : event.target.value)}>
        {attempts.map(item => <option key={item.id} value={item.id}>{t('attemptOption', { n: item.number, state: stateWord(item.state) })}</option>)}
      </select>}
    </div>
    {changes.isPending && <p role="status">{t('readingFiles')}</p>}
    {changes.error && <ErrorLine error={changes.error} />}
    {changes.data && <Evidence data={changes.data} attempt={attempt} />}
  </section>
}
