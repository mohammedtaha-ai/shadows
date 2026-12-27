// One job: each plan's branch with its pull request and next step, then what each task changed.
import { tr } from '@/i18n'
import { useQueries, useQuery } from '@tanstack/react-query'
import { FileDiff, GitCommitHorizontal } from 'lucide-react'
import { attemptDiffQuery, projectExecutionsQuery } from '@/api/runs'
import { taskLabel } from '@/api/task-label'
import { SkeletonContent } from '@/components/ui/skeleton'
import { PanelBranches } from '../../branches/panel-branches'
import { usePanelBranches } from '../../branches/use-panel-branches'
import { standing } from '../../branches/words'
import { ErrorLine } from '../../error-line'
import { usePanels } from '../panels-context'
import { Counts, type Folds, Quiet, quietLink, Rows, rowButton, Section } from './section'

const TASKS = 6
const FILES = 4

export function ChangesSection({ projectId, folds }: { projectId: string; folds: Folds }) {
  const { open } = usePanels()
  const executions = useQuery(projectExecutionsQuery(projectId))
  const committed = executions.data?.filter(row => row.state === 'committed') ?? []
  const shown = committed.slice(0, TASKS)
  const diffs = useQueries({ queries: shown.map(row => attemptDiffQuery(row.id)) })
  const branches = usePanelBranches(projectId)
  const waiting = branches.plans.find(plan => plan.branch.state !== 'merged' && plan.branch.state !== 'closed')
  const all = diffs.flatMap(diff => diff.data ?? [])
  const sum = (files: readonly { added: number; removed: number }[], key: 'added' | 'removed') => files.reduce((total, file) => total + file[key], 0)
  return (
    <Section id="changes" title={tr('panels.changes')} icon={FileDiff} folds={folds} holds={committed.length > 0 || branches.plans.length > 0}
      summary={waiting !== undefined ? standing(waiting.branch).label
        : all.length > 0 ? <Counts added={sum(all, 'added')} removed={sum(all, 'removed')} /> : executions.data && committed.length === 0 ? tr('panels.none') : undefined}>
      <PanelBranches projectId={projectId} {...branches} />
      {executions.isPending && <SkeletonContent label={tr('panels.readingChanges')} className="p-3" />}
      {executions.isError && <div className="p-3"><ErrorLine error={executions.error} onRetry={() => void executions.refetch()} /></div>}
      <Rows>
        {shown.map((row, at) => {
          const files = diffs[at]?.data
          return (
            <li key={row.id}>
              <button type="button" onClick={() => open('changes', row)} className={rowButton}>
                <GitCommitHorizontal aria-hidden className="mt-0.5 size-4 shrink-0 self-start text-success" />
                <span className="min-w-0 flex-1">
                  <bdi className="block truncate text-[13px] font-medium">{taskLabel(row.task)} · {row.task_title ?? row.plan_title ?? tr('panels.task')}</bdi>
                  {files?.slice(0, FILES).map(file => (
                    <span key={file.path} className="flex items-center gap-2 text-muted-foreground">
                      <bdi dir="ltr" title={file.path} className="min-w-0 flex-1 truncate text-start font-mono text-2xs">{file.path}</bdi>
                      <span dir="ltr" className="shrink-0 font-mono text-2xs tabular-nums">+{file.added} −{file.removed}</span>
                    </span>
                  ))}
                  {files !== undefined && files.length > FILES && <span className="block text-2xs text-faint-foreground">{tr('panels.andMore', { count: files.length - FILES })}</span>}
                </span>
                {files !== undefined && <span className="self-start"><Counts added={sum(files, 'added')} removed={sum(files, 'removed')} /></span>}
              </button>
            </li>
          )
        })}
      </Rows>
      {committed.length > TASKS && <Quiet><button type="button" className={quietLink} onClick={() => open('changes')}>{tr('panels.allTasks', { count: committed.length })}</button></Quiet>}
      {executions.data !== undefined && committed.length === 0 && branches.plans.length === 0 && <Quiet>{tr('panels.noTaskHasChangedAFileYet')}</Quiet>}
    </Section>
  )
}
