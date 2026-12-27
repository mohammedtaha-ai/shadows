// One job: one branch as it stands: its name and base, what it changed, Core's sentence, its pull
// request and the next step. The Activity panel and the plan page show the same.
import { said, tr } from '@/i18n'
import { cn } from 'cn'
import { ArrowRight, Folder, GitBranch, TriangleAlert } from 'lucide-react'
import type { ReactNode } from 'react'
import type { Branch, ProjectBranching } from '@/api/branches'
import { taskLabel } from '@/api/task-label'
import { Counts } from '../panels/activity/section'
import { BranchActions } from './actions'
import { PullRequest } from './checks'
import { Comments } from './comments'
import { standing } from './words'

export function BranchView({ workflowId, branch, settings, children }: {
  workflowId: string
  branch: Branch
  settings: ProjectBranching
  /** What the page adds under the branch: its commits, files and folder commands. */
  children?: ReactNode
}) {
  const { label, tone } = standing(branch)
  const started = branch.state !== 'planned' && branch.state !== 'none'
  return (
    <div className="space-y-2">
      <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
        <span className={cn('shrink-0 rounded-md border px-2 py-0.5 text-xs font-medium', tone)}>{label}</span>
        {branch.task !== null && <span className="text-xs font-medium">{tr('branches.sOwnBranch', { task: taskLabel(branch.task) })}</span>}
        {branch.branch !== null && <span dir="ltr" className="flex min-w-0 items-center gap-1.5 font-mono text-xs">
          <GitBranch aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
          <bdi className="min-w-0 truncate" title={branch.branch}>{branch.branch}</bdi>
          {branch.base !== null && <>
            <ArrowRight aria-label={tr('branches.into')} className="size-3 shrink-0 text-faint-foreground" />
            <bdi className="shrink-0">{branch.base}</bdi>
          </>}
        </span>}
        {started && branch.file_count > 0 && <Counts added={branch.added} removed={branch.removed} />}
      </div>
      <p dir="auto" className="text-[13px] leading-5 text-secondary-foreground">{said(branch.says)}</p>
      {branch.note !== null && <p className="flex gap-2 text-xs text-warning">
        <TriangleAlert aria-hidden className="mt-0.5 size-3.5 shrink-0" /><span dir="auto">{said(branch.note)}</span>
      </p>}
      {branch.separate_folder && started && branch.state !== 'merged' && branch.folder !== null && <Where label={tr('branches.worksIn')} path={branch.folder} />}
      {branch.kept_folder !== null && <Where label={tr('branches.keptItHoldsFilesThatWereNot')} path={branch.kept_folder} />}
      {branch.pull_request !== null && <PullRequest pull={branch.pull_request} />}
      <BranchActions workflowId={workflowId} branch={branch} settings={settings} />
      <Comments workflowId={workflowId} branch={branch} />
      {children}
    </div>
  )
}

function Where({ label, path }: { label: string; path: string }) {
  return (
    <p className="flex min-w-0 flex-wrap items-center gap-x-2 text-xs text-muted-foreground">
      <Folder aria-hidden className="size-3.5 shrink-0" />{label}
      <bdi dir="ltr" title={path} className="min-w-0 truncate font-mono text-2xs">{path}</bdi>
    </p>
  )
}
