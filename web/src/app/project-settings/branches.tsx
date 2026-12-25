// One job: what a project does with its plans' work, and whether GitHub can be reached for it.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { CircleCheck, TriangleAlert } from 'lucide-react'
import { projectBranchesQuery, saveProjectBranchesAnswer, setProjectBranching, type ProjectBranching } from '@/api/branches'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { SavingSwitch } from '../saving-switch'

export function Branches({ projectId }: { projectId: string }) {
  const client = useQueryClient()
  const read = useQuery(projectBranchesQuery(projectId))
  const data = read.data
  const save = (settings: ProjectBranching) => setProjectBranching(projectId, settings)
  const onSaved = (saved: Awaited<ReturnType<typeof save>>) => saveProjectBranchesAnswer(client, projectId, saved)
  const merge = useMutation({ retry: false, mutationFn: save, onSuccess: onSaved })
  if (data === undefined) return read.isError
    ? <ErrorLine error={read.error} onRetry={() => void read.refetch()} />
    : <SkeletonContent label="Reading the branch settings…" />
  const { settings, github, open } = data
  const toggle = (key: 'plan_branches' | 'pull_requests' | 'auto_merge', name: string, description: string, children?: React.ReactNode) => (
    <SavingSwitch name={name} description={description} enabled={settings[key]} request={{ project: projectId, setting: key }}
      send={enabled => save({ ...settings, [key]: enabled })} onSaved={onSaved}>{children}</SavingSwitch>
  )
  return (
    <section aria-label="Branches" className="space-y-3">
      <div className="surface-panel flex items-start gap-2.5 rounded-lg p-3 text-sm">
        {github.usable
          ? <CircleCheck aria-hidden className="mt-0.5 size-4 shrink-0 text-success" />
          : <TriangleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />}
        <div className="min-w-0 space-y-1">
          <p className="font-medium">{github.usable ? 'GitHub is connected' : 'GitHub is not connected'}</p>
          <p dir="auto" className="text-xs break-words text-muted-foreground">{github.says}</p>
          <p className="text-xs text-muted-foreground">
            {github.usable ? 'Shadows uses your own GitHub sign-in on this computer.'
              : 'Until it is, plans are merged on this computer. Shadows uses your own `gh` sign-in and never asks for a token.'}
          </p>
        </div>
      </div>
      {toggle('plan_branches', 'A branch for each plan',
        'Each plan\'s work stays on its own branch until it is merged. Off: every plan commits on the branch that is open. Plans that began keep their way.')}
      {settings.plan_branches && <>
        {toggle('pull_requests', 'Open pull requests',
          'When a plan is done, Shadows opens its pull request on GitHub and waits for the checks. Off: you merge on this computer.')}
        <fieldset className="surface-panel space-y-2 rounded-lg p-3 text-sm" disabled={merge.isPending}>
          <legend className="sr-only">How a branch is merged</legend>
          <p aria-hidden>How a branch is merged</p>
          {([['merge', 'Keep every commit'], ['squash', 'As one commit']] as const).map(([value, label]) => (
            <label key={value} className="flex items-center gap-2 text-xs">
              <input type="radio" name="merge-how" checked={settings.merge === value}
                onChange={() => merge.mutate({ ...settings, merge: value })} />{label}
            </label>
          ))}
          {merge.error !== null && <ErrorLine error={merge.error} />}
        </fieldset>
        {toggle('auto_merge', 'Merge by itself', 'Shadows merges a finished plan once every check passed.',
          settings.auto_merge && <p className="flex gap-2 text-xs text-warning">
            <TriangleAlert aria-hidden className="mt-0.5 size-3.5 shrink-0" />
            Work reaches your main branch without you reading it, and a repository with no checks has nothing to stop it.
          </p>)}
      </>}
      {open.length > 0 && <div className="space-y-1.5">
        <h2 className="pt-2 text-sm font-medium">Open branches</h2>
        <ul className="space-y-1.5">
          {open.map(branch => <li key={`${branch.plan_id}:${branch.task ?? 0}`} className="surface-panel rounded-lg p-3 text-xs">
            <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: branch.workflow_id }}
              className="font-medium underline-offset-4 hover:underline"><bdi>{branch.title}</bdi></Link>
            <p dir="ltr" className="truncate text-start font-mono text-2xs text-muted-foreground">{branch.branch} → {branch.base}</p>
            {branch.note !== null && <p dir="auto" className="text-warning">{branch.note}</p>}
          </li>)}
        </ul>
      </div>}
    </section>
  )
}
