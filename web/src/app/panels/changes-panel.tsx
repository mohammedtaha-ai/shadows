// One job: what changed in the project's files: what the folder holds uncommitted, this conversation's own edits, then each executor's.
import { taskLabel } from '@/api/task-label'
import { useQuery } from '@tanstack/react-query'
import { ArrowLeft, ChevronRight, GitCommitHorizontal } from 'lucide-react'
import { attemptDiffQuery, projectExecutionsQuery, type ProjectExecution } from '@/api/runs'
import { DiffTab } from '@/app/tasks/diff-tab'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { EditsSlot } from './conversation-slot'
import { FolderBranch } from './folder-branch'
import { FolderChanges } from './folder-changes'
import type { PanelProps } from './panel'
import { usePanels } from './panels-context'
import { useFreshFolder } from './use-fresh-folder'
import { useMessages } from '@/i18n'
import { panelsMessages } from './messages'

export function ChangesPanel({ context: { projectId, project, threadId }, state: opened, onState }: PanelProps<ProjectExecution>) {
  const t = useMessages(panelsMessages)
  const executions = useQuery({ ...projectExecutionsQuery(projectId), enabled: !project.assistant })
  const { openFile } = usePanels()
  useFreshFolder(projectId)
  const committed = executions.data?.filter(row => row.state === 'committed') ?? []
  if (opened !== undefined) return (
    <section aria-label={t('executorChanges')} className="flex min-h-0 flex-1 flex-col">
      <header className="flex items-center gap-2 border-b border-border/70 px-3 py-2">
        <button type="button" aria-label={t('backToChanges')} onClick={() => onState(undefined)} className="grid size-7 place-items-center rounded-md hover:bg-muted">
          <ArrowLeft className="size-4 rtl:rotate-180" aria-hidden />
        </button>
        <h2 className="min-w-0 truncate text-sm font-medium">{taskLabel(opened.task)} · <bdi>{opened.task_title ?? opened.plan_title}</bdi></h2>
      </header>
      <div className="min-h-0 flex-1 overflow-y-auto"><DiffTab attempt={opened} /></div>
    </section>
  )
  return (
    <div className="min-h-0 flex-1 space-y-5 overflow-y-auto p-4">
      {!project.assistant && project.directory != null && <section aria-label={t('folder')} className="space-y-2">
        <h2 className="text-xs font-semibold text-muted-foreground">{t('folder')}</h2>
        <FolderBranch projectId={projectId} />
        <FolderChanges projectId={projectId} onOpen={path => openFile({ path }, 'changes')} />
      </section>}
      {threadId !== undefined && <section aria-label={t('thisConversation')} className="space-y-2">
        <h2 className="text-xs font-semibold text-muted-foreground">{t('thisConversation')}</h2>
        <EditsSlot />
      </section>}
      {!project.assistant && <section aria-label={t('executors')} className="space-y-1">
        <h2 className="mb-2 text-xs font-semibold text-muted-foreground">{t('executors')}</h2>
        {executions.error !== null && <ErrorLine error={executions.error} />}
        {executions.isPending && <SkeletonContent label={t('readingExecutions')} />}
        {executions.data !== undefined && committed.length === 0 && <p className="text-sm text-muted-foreground">{t('noCommit')}</p>}
        {committed.map(row => (
          <button key={row.id} type="button" onClick={() => onState(row)}
            className="-mx-2 flex w-[calc(100%+1rem)] items-center gap-2.5 rounded-lg px-2 py-2 text-start hover:bg-muted">
            <GitCommitHorizontal aria-hidden className="size-4 shrink-0 text-success" />
            <span className="min-w-0 flex-1">
              <bdi className="block truncate text-sm">{taskLabel(row.task)} · {row.task_title ?? t('task')}</bdi>
              <span className="block truncate text-xs text-muted-foreground"><bdi>{row.plan_title ?? t('plan')}</bdi> · v{row.version}</span>
            </span>
            <Totals attemptId={row.id} />
            <ChevronRight aria-hidden className="size-3.5 shrink-0 text-faint-foreground rtl:-scale-x-100" />
          </button>
        ))}
      </section>}
    </div>
  )
}

function Totals({ attemptId }: { attemptId: string }) {
  const diff = useQuery(attemptDiffQuery(attemptId)).data
  if (diff === undefined) return null
  const sum = (key: 'added' | 'removed') => diff.reduce((total, file) => total + file[key], 0)
  return <span className="shrink-0 font-mono text-xs tabular-nums"><span className="text-success">+{sum('added')}</span> <span className="text-destructive-foreground">−{sum('removed')}</span></span>
}
