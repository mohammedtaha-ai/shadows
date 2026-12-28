// One job: what a project does with its plans' work, and whether GitHub can be reached for it.
import { tr, said } from '@/i18n'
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
    : <SkeletonContent label={tr('projectSettings.readingTheBranchSettings')} />
  const { settings, github, open } = data
  const toggle = (key: 'plan_branches' | 'pull_requests' | 'auto_merge', name: string, description: string, children?: React.ReactNode) => (
    <SavingSwitch name={name} description={description} enabled={settings[key]} request={{ project: projectId, setting: key }}
      send={enabled => save({ ...settings, [key]: enabled })} onSaved={onSaved}>{children}</SavingSwitch>
  )
  return (
    <section aria-label={tr('projectSettings.branches')} className="space-y-3">
      <div className="surface-panel flex items-start gap-2.5 rounded-lg p-3 text-sm">
        {github.usable
          ? <CircleCheck aria-hidden className="mt-0.5 size-4 shrink-0 text-success" />
          : <TriangleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />}
        <div className="min-w-0 space-y-1">
          <p className="font-medium">{github.usable ? tr('projectSettings.githubIsConnected') : tr('projectSettings.githubIsNotConnected')}</p>
          <p dir="auto" className="text-xs break-words text-muted-foreground">{said(github.says)}</p>
          <p className="text-xs text-muted-foreground">
            {github.usable ? tr('projectSettings.shadowsUsesYourOwnGithubSignIn')
              : tr('projectSettings.untilItIsPlansAreMergedOn')}
          </p>
        </div>
      </div>
      {toggle('plan_branches', tr('projectSettings.aBranchForEachPlan'),
        tr('projectSettings.eachPlansWorkStaysOnItsOwn'))}
      {settings.plan_branches && <>
        {toggle('pull_requests', tr('projectSettings.openPullRequests'),
          tr('projectSettings.whenAPlanIsDoneShadowsOpens'))}
        <fieldset className="surface-panel space-y-2 rounded-lg p-3 text-sm" disabled={merge.isPending}>
          <legend className="sr-only">{tr('projectSettings.howABranchIsMerged')}</legend>
          <p aria-hidden>{tr('projectSettings.howABranchIsMerged')}</p>
          {([['merge', tr('projectSettings.keepEveryCommit')], ['squash', tr('projectSettings.asOneCommit')]] as const).map(([value, label]) => (
            <label key={value} className="flex items-center gap-2 text-xs">
              <input type="radio" name="merge-how" checked={settings.merge === value}
                onChange={() => merge.mutate({ ...settings, merge: value })} />{label}
            </label>
          ))}
          {merge.error !== null && <ErrorLine error={merge.error} />}
        </fieldset>
        {toggle('auto_merge', tr('projectSettings.mergeByItself'), tr('projectSettings.shadowsMergesAFinishedPlanOnceEvery'),
          settings.auto_merge && <p className="flex gap-2 text-xs text-warning">
            <TriangleAlert aria-hidden className="mt-0.5 size-3.5 shrink-0" />
            {tr('projectSettings.workReachesYourMainBranchWithoutYou')}
          </p>)}
      </>}
      {open.length > 0 && <div className="space-y-1.5">
        <h2 className="pt-2 text-sm font-medium">{tr('projectSettings.openBranches')}</h2>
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
