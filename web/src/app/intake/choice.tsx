// One job: what happens with the project's structure: keep it, order new work, or order all of it.
import { cn } from 'cn'
import { Check } from 'lucide-react'
import { useState } from 'react'
import type { Intake, IntakeChoice, IntakeReport } from '@/api/intake'
import { Button } from '@/components/ui/button'
import { fieldClass } from '@/components/ui/input'
import { ErrorLine } from '../error-line'
import { useChooseIntake } from './use-intake'
import { CHOSEN } from './words'

export function Choice({ projectId, view, report, done }: {
  projectId: string; view: Intake; report: IntakeReport; done: () => void
}) {
  const choose = useChooseIntake(projectId, done)
  const fits = report.fits?.structure
  const [picked, setPicked] = useState<string | null>(null)
  const structure = picked ?? fits ?? report.candidates[0]?.structure
  const name = report.candidates.find(candidate => candidate.structure === structure)?.name
  const cards: { choice: IntakeChoice; does: string; needs: boolean }[] = [
    { choice: 'keep', needs: false, does: 'Its own structure is written down and followed from now on. No code moves.' },
    { choice: 'new_only', needs: true, does: `New code follows ${name ?? 'the structure'}. What old code breaks stays listed until a task touches it.` },
    { choice: 'reorder', needs: true, does: `A plan you approve also moves the old code into ${name ?? 'the structure'}, area by area, without changing what it does. It works on its own branch, so yours stays as it is until you merge.` },
  ]
  return <div className="space-y-3">
    {report.candidates.length > 0 && <label className="flex flex-wrap items-center gap-2 text-sm">
      <span>Structure to order by</span>
      <select className={cn(fieldClass, 'w-auto text-sm')} value={structure} disabled={choose.isPending} onChange={event => setPicked(event.target.value)}>
        {report.candidates.map(candidate => <option key={candidate.structure} value={candidate.structure}>
          {candidate.name}{candidate.structure === fits ? ' (Planner recommends)' : ''}
        </option>)}
      </select>
    </label>}
    <ul className="grid gap-3 md:grid-cols-3">{cards.map(card => {
      const chosen = view.choice === card.choice
      const advised = report.advises?.choice === card.choice
      return <li key={card.choice} className={cn('flex flex-col gap-3 rounded-2xl border p-4', chosen ? 'border-accent-line bg-accent/20' : 'border-border bg-card')}>
        <div className="space-y-1.5">
          <h3 className="flex items-center gap-1.5 text-sm font-semibold">{chosen && <Check aria-hidden className="size-4 text-accent-line" />}{CHOSEN[card.choice]}</h3>
          <p className="text-sm text-muted-foreground">{card.does}</p>
          {advised && <p className="text-sm"><span className="font-medium text-accent-line">The Planner advises this.</span>{' '}<bdi>{report.advises?.why}</bdi></p>}
        </div>
        <Button className="mt-auto" variant={advised && view.choice === null ? 'default' : 'outline'}
          disabled={choose.isPending || (card.needs && structure === undefined)}
          onClick={() => choose.mutate({ choice: card.choice, structure: card.needs ? structure : undefined })}>
          {chosen ? 'Chosen' : `Choose: ${CHOSEN[card.choice].toLowerCase()}`}
        </Button>
      </li>
    })}</ul>
    {choose.error && <ErrorLine error={choose.error} />}
  </div>
}
