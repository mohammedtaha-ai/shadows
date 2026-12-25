// One job: offering to read a project Shadows did not build: how big it is, what reading it uses,
// who reads, and what skipping means.
import { useState } from 'react'
import { BookOpenText } from 'lucide-react'
import type { Intake, ReaderChoice } from '@/api/intake'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'
import { RunsOnFields } from '../executor-choice'
import { NOTHING_CHOSEN, runsOnText, useRunsOn } from '../runs-on'
import { useSkipIntake, useStartIntake } from './use-intake'
import { many, tokens } from './words'

const SHADES = ['bg-accent-line', 'bg-accent-line/70', 'bg-accent-line/50', 'bg-accent-line/30', 'bg-muted-foreground/30']

/** The most used languages as one bar with its names under it. */
export function Languages({ size }: { size: Intake['size'] }) {
  const shown = size.languages.slice(0, 4)
  const rest = size.files - shown.reduce((sum, language) => sum + language.files, 0)
  const parts = rest > 0 ? [...shown, { language: 'other', files: rest }] : shown
  return <div className="space-y-1.5" dir="ltr">
    <div aria-hidden className="flex h-1.5 gap-0.5 overflow-hidden rounded-full">
      {parts.map((part, i) => <span key={part.language} className={SHADES[i]} style={{ flexGrow: part.files }} />)}
    </div>
    <ul className="flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted-foreground">
      {parts.map((part, i) => <li key={part.language} className="flex items-center gap-1.5">
        <span aria-hidden className={`size-2 rounded-full ${SHADES[i]}`} />{part.language} {part.files}
      </li>)}
    </ul>
  </div>
}

export function IntakeOffer({ projectId, view }: { projectId: string; view: Intake }) {
  const [edits, setEdits] = useState<ReaderChoice | null>(null)
  const [picking, setPicking] = useState(false)
  const reader = edits ?? view.reader ?? NOTHING_CHOSEN
  const state = useRunsOn(reader)
  const start = useStartIntake(projectId)
  const skip = useSkipIntake(projectId)
  const skipped = view.state === 'skipped'
  const busy = start.isPending || skip.isPending
  const usable = reader.model !== '' && (edits === null || state.offered)
  const error = start.error ?? skip.error
  return (
    <section aria-label="Read the existing code" className="surface-panel space-y-4 rounded-2xl border border-accent-line/35 p-4 text-start sm:p-5">
      <div className="flex items-start gap-3">
        <BookOpenText aria-hidden className="mt-0.5 size-5 shrink-0 text-accent-line" />
        <div className="min-w-0 space-y-1">
          <h2 className="text-base font-semibold">This project already has code Shadows does not know</h2>
          <p className="text-sm text-muted-foreground">Read it first, so plans start from what is really there. Reading changes nothing.</p>
        </div>
      </div>
      <Languages size={view.size} />
      <p className="text-sm">
        <strong className="font-semibold">{many(view.size.files, 'file')}</strong>, read by {many(view.area_count, 'reader')}, one per area.
        It uses <strong className="font-semibold">about {tokens(view.estimated_tokens)} tokens</strong> of your limit.
      </p>
      <div className="space-y-2">
        <p className="flex flex-wrap items-center gap-x-2 text-xs text-muted-foreground">
          <span>Reads with <bdi className="text-foreground">{reader.model === '' ? 'no model chosen' : runsOnText(reader, state)}</bdi></span>
          <button type="button" aria-expanded={picking} onClick={() => setPicking(!picking)}
            className="rounded font-medium text-accent-line underline underline-offset-2 outline-none focus-visible:ring-3 focus-visible:ring-ring/50">
            {picking ? 'Done' : 'Change'}
          </button>
        </p>
        {picking && <div className="max-w-sm"><RunsOnFields label="Reader" value={reader} state={state} pending={busy} onChange={setEdits} /></div>}
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <Button size="lg" disabled={busy || !usable} onClick={() => start.mutate({
          reader: { ...reader, effort: edits !== null && state.efforts.length === 0 ? null : reader.effort },
        })}>{start.isPending ? 'Starting…' : 'Start reading'}</Button>
        {!skipped && <Button size="lg" variant="ghost" disabled={busy} onClick={() => skip.mutate({})}>Skip</Button>}
      </div>
      <p className="text-xs text-muted-foreground">
        {skipped ? 'You skipped it. The Planner plans without knowing this code.'
          : 'If you skip, the Planner plans new work without knowing this code. You can read it later.'}
      </p>
      {error && <ErrorLine error={error} />}
    </section>
  )
}
