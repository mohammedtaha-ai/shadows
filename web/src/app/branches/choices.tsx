// One job: what the person chooses for one plan's branch; Core refuses what can no longer change.
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useState, type FormEvent } from 'react'
import { choosePlanBranch, invalidateBranches, savePlanBranchAnswer, type PlanChoices, type ProjectBranching } from '@/api/branches'
import { taskLabel } from '@/api/task-label'
import type { Plan } from '@/api/workflows'
import { Button } from '@/components/ui/button'
import { Dialog, DialogClose, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { fieldClass } from '@/components/ui/input'
import { ErrorLine } from '../error-line'

export function ChoicesDialog({ plan, choices, settings, open, onClose }: {
  plan: Plan; choices: PlanChoices; settings: ProjectBranching; open: boolean; onClose: () => void
}) {
  return (
    <Dialog open={open} onOpenChange={next => { if (!next) onClose() }}>
      {open && <DialogContent className="max-h-[90dvh] overflow-y-auto">
        <DialogHeader>
          <DialogTitle>This plan's branch</DialogTitle>
          <DialogDescription><bdi>{plan.title}</bdi></DialogDescription>
        </DialogHeader>
        <Form plan={plan} choices={choices} settings={settings} onClose={onClose} />
      </DialogContent>}
    </Dialog>
  )
}

function Form({ plan, choices, settings, onClose }: { plan: Plan; choices: PlanChoices; settings: ProjectBranching; onClose: () => void }) {
  const cache = useQueryClient()
  const [chosen, setChosen] = useState(choices)
  const change = (part: Partial<PlanChoices>) => setChosen(now => ({ ...now, ...part }))
  const save = useMutation({
    retry: false,
    mutationFn: () => choosePlanBranch(plan.id, chosen),
    onSuccess: async saved => {
      await savePlanBranchAnswer(cache, plan.id, saved)
      invalidateBranches(cache)
      onClose()
    },
  })
  const submit = (event: FormEvent) => { event.preventDefault(); save.mutate() }
  const merge = [
    { value: null, label: `As the project says (${settings.auto_merge ? 'by itself' : 'I merge'})` },
    { value: true, label: 'Merge by itself once every check passes' },
    { value: false, label: 'Wait for me to merge' },
  ]
  return (
    <form onSubmit={submit} className="space-y-4 text-sm">
      <fieldset className="space-y-1.5">
        <legend className="mb-1.5 font-medium">Merging</legend>
        {merge.map(option => <label key={String(option.value)} className="flex items-center gap-2">
          <input type="radio" name="auto-merge" checked={chosen.auto_merge === option.value}
            onChange={() => change({ auto_merge: option.value })} />{option.label}
        </label>)}
        {chosen.auto_merge === true && <p className="text-xs text-warning">Its work reaches the main branch without you reading it.</p>}
      </fieldset>
      <label className="flex items-start gap-2">
        <input type="checkbox" className="mt-0.5" checked={chosen.separate_folder ?? false}
          onChange={event => change({ separate_folder: event.target.checked })} />
        <span>Work in a folder of its own, beside the project's</span>
      </label>
      <fieldset className="space-y-1.5">
        <legend className="mb-1.5 font-medium">Tasks with a branch and a pull request of their own</legend>
        <div className="max-h-40 space-y-1.5 overflow-y-auto">
          {plan.tasks.map(task => <label key={task.id} className="flex items-center gap-2">
            <input type="checkbox" checked={chosen.own_tasks?.includes(task.number) ?? false}
              onChange={event => change({ own_tasks: event.target.checked
                ? [...(chosen.own_tasks ?? []), task.number] : (chosen.own_tasks ?? []).filter(number => number !== task.number) })} />
            <bdi className="min-w-0 truncate">{taskLabel(task.number)} · {task.title}</bdi>
          </label>)}
        </div>
      </fieldset>
      <div className="space-y-2">
        <label className="block space-y-1">
          <span className="font-medium">Pull request title</span>
          <input dir="auto" className={fieldClass} value={chosen.title ?? ''} maxLength={200}
            onChange={event => change({ title: event.target.value || null })} />
        </label>
        <label className="block space-y-1">
          <span className="font-medium">Pull request text</span>
          <textarea dir="auto" rows={4} className={fieldClass} value={chosen.body ?? ''}
            onChange={event => change({ body: event.target.value || null })} />
        </label>
        <p className="text-xs text-muted-foreground">Left empty, Shadows writes them from the plan.</p>
      </div>
      {save.error !== null && <ErrorLine error={save.error} />}
      <DialogFooter>
        <DialogClose render={<Button type="button" variant="outline" />}>Cancel</DialogClose>
        <Button type="submit" disabled={save.isPending}>Save</Button>
      </DialogFooter>
    </form>
  )
}
