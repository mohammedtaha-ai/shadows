import { useState } from 'react'
import type { ExecutorChoice, ExecutorInput } from '@/api/runs'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'
import { RunsOnFields } from '../executor-choice'
import { NOTHING_CHOSEN, runsOnText, useRunsOn } from '../runs-on'

const CHOSEN_BY: Record<ExecutorChoice['chosen_by'], string> = {
  person: 'Chosen by you',
  planner: 'Chosen by the Planner',
  external: 'Chosen by an external agent',
  default: 'The default for executors',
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
    <section aria-label="Executor settings" className="space-y-3">
      <h3 className="text-sm font-semibold">Executor</h3>
      {saved === null ? <p className="text-xs text-muted-foreground">No executor chosen yet</p> : (
        <p className="break-words text-xs text-muted-foreground">
          Saved: {runsOnText(saved, state)} · {CHOSEN_BY[saved.chosen_by]}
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
        <RunsOnFields label="Executor" value={selection} state={state} pending={pending} onChange={setEdits} />
        <Button type="submit" size="sm" disabled={!canSave || pending}>{pending ? 'Saving…' : 'Save executor'}</Button>
        {error && <ErrorLine error={error} />}
      </form>
    </section>
  )
}
