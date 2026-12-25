// One job: what the person can do with a branch now: one next step, the quieter ones beside it, and
// the reason where there is none. What is allowed, and why not, is Core's.
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { GitMerge, GitPullRequestCreate, RefreshCw } from 'lucide-react'
import { useRef, useState } from 'react'
import { actOnBranch, invalidateBranches, savePlanBranchAnswer, type Branch, type BranchAct, type ProjectBranching } from '@/api/branches'
import { attemptFor, type Attempt } from '@/api/command-id'
import { Button } from '@/components/ui/button'
import { Dialog, DialogClose, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { ErrorLine } from '../error-line'
import { mergeWords } from './words'

export function useAct(workflowId: string, task: number | null) {
  const cache = useQueryClient()
  const attempt = useRef<Attempt | null>(null)
  return useMutation({
    retry: false,
    mutationFn: (act: BranchAct) => {
      attempt.current = attemptFor(attempt.current, { workflowId, task, act })
      return actOnBranch(workflowId, attempt.current.commandId, act, task)
    },
    onSuccess: async saved => {
      attempt.current = null
      await savePlanBranchAnswer(cache, workflowId, saved)
      invalidateBranches(cache)
    },
    // A refusal means what was shown is old: read it again.
    onError: () => { attempt.current = null; invalidateBranches(cache) },
  })
}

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
  const reason = next === null ? can.merge.reason : null
  const run = (kind: BranchAct) => { act.mutate(kind, { onSuccess: () => setAsked(null) }) }
  const update = `Update from ${branch.base}`
  return (
    <div className="space-y-2">
      {conflicts && <p className="text-xs text-destructive-foreground">
        It clashes with newer changes on <bdi>{branch.base}</bdi>. Updating sends an executor to settle them.
      </p>}
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
        {next === 'merge' && <Button disabled={act.isPending} onClick={() => { act.reset(); setAsked('merge') }}><GitMerge />Merge</Button>}
        {next === 'update' && <Button disabled={act.isPending} onClick={() => run('update')}><RefreshCw />{update}</Button>}
        {next === 'open_pull_request' && <Button disabled={act.isPending} onClick={() => run('open_pull_request')}><GitPullRequestCreate />Open pull request</Button>}
        {reason !== null && <p dir="auto" className="min-w-0 basis-full text-xs text-muted-foreground">{reason}</p>}
        {can.merge_anyway.allowed && <Button variant="outline" size="sm" disabled={act.isPending}
          onClick={() => { act.reset(); setAsked('merge_anyway') }}>Merge anyway</Button>}
        {can.update.allowed && next !== 'update' && <Button variant="ghost" size="sm" className="text-muted-foreground"
          disabled={act.isPending} onClick={() => run('update')}>{update}</Button>}
        {can.close.allowed && <Button variant="ghost" size="sm" className="text-muted-foreground"
          disabled={act.isPending} onClick={() => { act.reset(); setAsked('close') }}>Set aside</Button>}
      </div>
      {asked === null && act.error !== null && <ErrorLine error={act.error} />}
      <Dialog open={asked !== null} onOpenChange={open => { if (!open) setAsked(null) }}>
        {asked !== null && <DialogContent>
          <DialogHeader>
            <DialogTitle>{asked === 'close' ? 'Set this branch aside?' : <>Merge into <bdi>{branch.base}</bdi>?</>}</DialogTitle>
            <DialogDescription>
              {asked === 'close'
                ? <>Nothing goes into <bdi>{branch.base}</bdi>. The branch is kept, and the plan's next task takes it up again.</>
                : <bdi>{mergeWords(branch, settings)}</bdi>}
            </DialogDescription>
          </DialogHeader>
          {asked === 'merge_anyway' && <div className="rounded-lg border border-destructive/30 bg-destructive/10 p-3 text-sm">
            <p dir="auto">{can.merge.reason}</p>
            {failed.length > 0 && <ul className="mt-1 list-disc ps-5">{failed.map((name, at) => <li key={at}><bdi>{name}</bdi></li>)}</ul>}
          </div>}
          {act.error !== null && <ErrorLine error={act.error} />}
          <DialogFooter>
            <DialogClose render={<Button variant="outline" />}>Cancel</DialogClose>
            <Button variant={asked === 'merge' ? 'default' : 'destructive'} disabled={act.isPending} onClick={() => run(asked)}>
              {asked === 'close' ? 'Set aside' : asked === 'merge' ? 'Merge' : 'Merge anyway'}
            </Button>
          </DialogFooter>
        </DialogContent>}
      </Dialog>
    </div>
  )
}
