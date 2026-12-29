// One job: the plan's branch under the plan page's title, with its commits, its files, what runs
// from its own folder and the plan's choices.
import { tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { Settings2 } from 'lucide-react'
import { useState, type ReactNode } from 'react'
import { planBranchQuery, type Branch } from '@/api/branches'
import { environmentQuery } from '@/api/environment'
import { taskLabel } from '@/api/task-label'
import type { Plan } from '@/api/workflows'
import { Button } from '@/components/ui/button'
import { useEnvironment } from '@/stream'
import { RunAddress, RunControls, RunState } from '../environment'
import { ErrorLine } from '../error-line'
import { Counts } from '../panels/activity/section'
import { BranchView } from './branch-view'
import { ChoicesDialog } from './choices'

const AT_WORK = new Set<Branch['state']>(['open', 'checking', 'review', 'merging'])

export function PlanBranchStrip({ projectId, plan, archived }: { projectId: string; plan: Plan; archived: boolean }) {
  const read = useQuery(planBranchQuery(plan.id))
  const [choosing, setChoosing] = useState(false)
  const data = read.data
  if (data === undefined) return read.isError
    ? <div className="border-b border-border px-6 py-2"><ErrorLine error={read.error} onRetry={() => void read.refetch()} /></div>
    : null
  const branches = [data.branch, ...data.task_branches]
  if (branches.every(branch => branch.state === 'none' && branch.says === '')) return null
  return (
    <section aria-label={tr('branches.branch')} className="max-h-[45%] shrink-0 overflow-y-auto border-b border-border bg-card/50 px-4 py-3 sm:px-6">
      <div className="max-w-3xl space-y-4">
        {branches.map((branch, at) => <BranchView key={branch.task ?? 0} workflowId={plan.id} branch={branch} settings={data.project}>
          <div className="flex flex-wrap items-start gap-x-4 gap-y-1">
            <Commits branch={branch} />
            <Files branch={branch} />
            {at === 0 && !archived && data.project.plan_branches && branch.state !== 'merged' &&
              <Button variant="link" size="sm" className="h-auto p-0 text-xs text-muted-foreground" onClick={() => setChoosing(true)}>
                <Settings2 />{tr('branches.branchOptions')}
              </Button>}
          </div>
          {branch.separate_folder && AT_WORK.has(branch.state) && <FolderCommands projectId={projectId} workflowId={plan.id} />}
        </BranchView>)}
        {read.isError && <ErrorLine error={read.error} onRetry={() => void read.refetch()} />}
      </div>
      <ChoicesDialog plan={plan} choices={data.choices} settings={data.project} open={choosing} onClose={() => setChoosing(false)} />
    </section>
  )
}

function More({ summary, children }: { summary: ReactNode; children: ReactNode }) {
  return (
    <details className="min-w-0 text-xs open:basis-full">
      <summary className="w-fit cursor-pointer rounded text-muted-foreground outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50">{summary}</summary>
      <ul className="mt-1.5 max-h-48 space-y-1 overflow-y-auto">{children}</ul>
    </details>
  )
}

function Commits({ branch }: { branch: Branch }) {
  if (branch.commit_count === 0) return null
  return (
    <More summary={tr('branches.commits', { count: branch.commit_count })}>
      {branch.commits.map(commit => <li key={commit.sha} className="flex gap-2">
        {commit.task !== null && <span className="shrink-0 font-mono text-muted-foreground">{taskLabel(commit.task)}</span>}
        <bdi className="min-w-0 truncate" title={commit.subject}>{commit.subject}</bdi>
      </li>)}
      {branch.commit_count > branch.commits.length && <li className="text-muted-foreground">{tr('branches.andOlder', { commit_count: branch.commit_count - branch.commits.length })}</li>}
    </More>
  )
}

function Files({ branch }: { branch: Branch }) {
  if (branch.file_count === 0) return null
  return (
    <More summary={tr('branches.filesChanged', { count: branch.file_count })}>
      {branch.files.map(file => <li key={file.path} className="flex items-center gap-2">
        <bdi dir="ltr" title={file.path} className="min-w-0 flex-1 truncate text-start font-mono text-2xs">{file.path}</bdi>
        {file.added !== null && file.removed !== null ? <Counts added={file.added} removed={file.removed} /> : <span className="text-muted-foreground">{tr('branches.binary')}</span>}
      </li>)}
      {branch.file_count > branch.files.length && <li className="text-muted-foreground">{tr('branches.andMore', { file_count: branch.file_count - branch.files.length })}</li>}
    </More>
  )
}

/** The project's commands, run from the plan's own folder to try its work before the merge. */
function FolderCommands({ projectId, workflowId }: { projectId: string; workflowId: string }) {
  const commands = useQuery(environmentQuery(projectId)).data?.content.commands ?? []
  const live = useEnvironment(projectId)
  if (commands.length === 0) return null
  return (
    <div className="space-y-1.5 text-xs">
      <p className="text-muted-foreground">{tr('branches.tryItFromThisPlansFolder')}</p>
      <ul className="space-y-1.5">
        {commands.map(command => {
          const run = live.runs[command.id]
          return <li key={command.id} className="flex flex-wrap items-center gap-2">
            <bdi className="font-medium">{command.name}</bdi>
            <RunControls projectId={projectId} command={command.id} name={command.name} run={run} workflow={workflowId} />
            {run !== undefined && <><RunState run={run} /><RunAddress run={run} /></>}
          </li>
        })}
      </ul>
    </div>
  )
}
