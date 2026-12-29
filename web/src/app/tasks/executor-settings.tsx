import { tr } from '@/i18n'
import { useState } from 'react'
import type { ExecutorChoice, ExecutorInput } from '@/api/runs'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'
import { RunsOnFields } from '../executor-choice'
import { NOTHING_CHOSEN, runsOnText, useRunsOn } from '../runs-on'

const CHOSEN_BY: Record<ExecutorChoice['chosen_by'], string> = {
  person: tr('tasks.chosenByYou'),
  planner: tr('tasks.chosenByThePlanner'),
  external: tr('tasks.chosenByAnExternalAgent'),
  default: tr('tasks.theDefaultForExecutors'),
}

export function ExecutorSettings({ saved, pending, error, save }: {
  saved: ExecutorChoice | null
  pending: boolean
  error: Error | null
  save: (input: ExecutorInput) => Promise<ExecutorChoice>
}) {
  const [edits, setEdits] = useState<ExecutorInput | null>(null)
  const selection = edits ?? saved ?? NOTHING_CHOSEN
  const { harness, model, effort } = selection
  const state = useRunsOn(selection)
  const changed = saved === null || saved.harness !== harness || saved.model !== model || saved.effort !== effort
  const canSave = changed && state.offered

  return (
    <section aria-label={tr('tasks.executorSettings')} className="space-y-3">
      <h3 className="text-sm font-semibold">{tr('tasks.executor')}</h3>
      {saved === null ? <p className="text-xs text-muted-foreground">{tr('tasks.noExecutorChosenYet')}</p> : (
        <p className="break-words text-xs text-muted-foreground">
          {tr('tasks.saved', { saved: runsOnText(saved, state), CHOSEN_BY: CHOSEN_BY[saved.chosen_by] })}
        </p>
      )}
      {state.harnesses.error && <ErrorLine error={state.harnesses.error} />}
      <form className="space-y-3" onSubmit={(event) => {
        event.preventDefault()
        if (!canSave || pending) return
        void save({ harness, model, effort: state.efforts.length === 0 ? null : effort }).then(
          () => setEdits(null), () => {},
        )
      }}>
        <RunsOnFields label={tr('tasks.executor')} value={selection} state={state} pending={pending} onChange={setEdits} />
        <Button type="submit" size="sm" disabled={!canSave || pending}>{pending ? tr('tasks.saving') : tr('tasks.saveExecutor')}</Button>
        {error && <ErrorLine error={error} />}
      </form>
    </section>
  )
}
