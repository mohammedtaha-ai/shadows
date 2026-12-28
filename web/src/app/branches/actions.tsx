// One job: what the person can do with a branch now: one next step, the quieter ones beside it, and
// the reason where there is none. What is allowed, and why not, is Core's.
import { Rich, tr, said } from '@/i18n'
import { cn } from 'cn'
import { GitMerge, GitPullRequestCreate, RefreshCw } from 'lucide-react'
import { useState } from 'react'
import type { Branch, BranchAct, ProjectBranching } from '@/api/branches'
import { Button } from '@/components/ui/button'
import { Dialog, DialogClose, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { ErrorLine } from '../error-line'
import { useAct } from './use-act'
import { mergeWords } from './words'

type Asked = 'merge' | 'merge_anyway' | 'close'

export function BranchActions({ workflowId, branch, settings }: { workflowId: string; branch: Branch; settings: ProjectBranching }) {
  const act = useAct(workflowId, branch.task)
  const [asked, setAsked] = useState<Asked | null>(null)
  const { can, state } = branch
  if (state === 'none' || state === 'planned' || state === 'merged' || state === 'closed' || state === 'merging') return null
  const conflicts = branch.pull_request?.conflicts === true
  const next = conflicts && can.update.allowed ? 'update'
    : can.open_pull_request.allowed ? 'open_pull_request'
      : can.merge.allowed && !conflicts ? 'merge' : null
  const failed = branch.pull_request?.checks.filter(check => check.state === 'failed').map(check => check.name) ?? []
  // Running checks are listed by name above: no line saying they run.
  const running = branch.pull_request?.checks_state === 'running' || branch.pull_request?.checks_state === 'waiting'
  const reason = next === null && !running ? can.merge.reason : null
  // Ghost buttons keep their padding; pulled back so their words line up with the text above.
  const onlyQuiet = next === null && !can.merge_anyway.allowed
  const run = (kind: BranchAct) => { act.mutate(kind, { onSuccess: () => setAsked(null) }) }
  const update = tr('branches.updateFrom', { base: branch.base })
  return (
    <div className="space-y-2">
      {conflicts && <p className="text-xs text-destructive-foreground">
        <Rich text="branches.itClashesWithNewerChangesOnUpdating" parts={{ bdi: <bdi>{branch.base}</bdi> }} />
      </p>}
      <div className={cn('flex flex-wrap items-center gap-x-3 gap-y-1.5', onlyQuiet && '-ms-2.5')}>
        {next === 'merge' && <Button disabled={act.isPending} onClick={() => { act.reset(); setAsked('merge') }}><GitMerge />{tr('branches.merge')}</Button>}
        {next === 'update' && <Button disabled={act.isPending} onClick={() => run('update')}><RefreshCw />{update}</Button>}
        {next === 'open_pull_request' && <Button disabled={act.isPending} onClick={() => run('open_pull_request')}><GitPullRequestCreate />{tr('branches.openPullRequest')}</Button>}
        {reason !== null && <p dir="auto" className={cn('min-w-0 basis-full text-xs text-muted-foreground', onlyQuiet && 'ps-2.5')}>{said(reason)}</p>}
        {can.merge_anyway.allowed && <Button variant="outline" size="sm" disabled={act.isPending}
          onClick={() => { act.reset(); setAsked('merge_anyway') }}>{tr('branches.mergeAnyway')}</Button>}
        {can.update.allowed && next !== 'update' && <Button variant="ghost" size="sm" className="text-muted-foreground"
          disabled={act.isPending} onClick={() => run('update')}>{update}</Button>}
        {can.close.allowed && <Button variant="ghost" size="sm" className="text-muted-foreground"
          disabled={act.isPending} onClick={() => { act.reset(); setAsked('close') }}>{tr('branches.setAside')}</Button>}
      </div>
      {asked === null && act.error !== null && <ErrorLine error={act.error} />}
      <Dialog open={asked !== null} onOpenChange={open => { if (!open) setAsked(null) }}>
        {asked !== null && <DialogContent>
          <DialogHeader>
            <DialogTitle>{asked === 'close' ? tr('branches.setThisBranchAside') : <><Rich text="branches.mergeInto" parts={{ bdi: <bdi>{branch.base}</bdi> }} /></>}</DialogTitle>
            <DialogDescription>
              {asked === 'close'
                ? <><Rich text="branches.nothingGoesIntoTheBranchIsKept" parts={{ bdi: <bdi>{branch.base}</bdi> }} /></>
                : <bdi>{mergeWords(branch, settings)}</bdi>}
            </DialogDescription>
          </DialogHeader>
          {asked === 'merge_anyway' && <div className="rounded-lg border border-destructive/30 bg-destructive/10 p-3 text-sm">
            <p dir="auto">{said(can.merge.reason ?? '')}</p>
            {failed.length > 0 && <ul className="mt-1 list-disc ps-5">{failed.map((name, at) => <li key={at}><bdi>{name}</bdi></li>)}</ul>}
          </div>}
          {act.error !== null && <ErrorLine error={act.error} />}
          <DialogFooter>
            <DialogClose render={<Button variant="outline" />}>{tr('branches.cancel')}</DialogClose>
            <Button variant={asked === 'merge' ? 'default' : 'destructive'} disabled={act.isPending} onClick={() => run(asked)}>
              {asked === 'close' ? tr('branches.setAside') : asked === 'merge' ? tr('branches.merge') : tr('branches.mergeAnyway')}
            </Button>
          </DialogFooter>
        </DialogContent>}
      </Dialog>
    </div>
  )
}
