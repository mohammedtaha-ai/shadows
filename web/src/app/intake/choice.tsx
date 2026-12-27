// One job: what happens with the project's structure: keep it, order new work, or order all of it.
import { tr } from '@/i18n'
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
    { choice: 'keep', needs: false, does: tr('intake.itsOwnStructureIsWrittenDownAnd') },
    { choice: 'new_only', needs: true, does: tr('intake.newOnlyDoes', { structure: name ?? tr('intake.theStructure') }) },
    { choice: 'reorder', needs: true, does: tr('intake.reorderDoes', { structure: name ?? tr('intake.theStructure') }) },
  ]
  return <div className="space-y-3">
    {report.candidates.length > 0 && <label className="flex flex-wrap items-center gap-2 text-sm">
      <span>{tr('intake.structureToOrderBy')}</span>
      <select className={cn(fieldClass, 'w-auto text-sm')} value={structure} disabled={choose.isPending} onChange={event => setPicked(event.target.value)}>
        {report.candidates.map(candidate => <option key={candidate.structure} value={candidate.structure}>
          {candidate.structure === fits ? tr('intake.plannerRecommends', { structure: candidate.name }) : candidate.name}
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
          {advised && <p className="text-sm"><span className="font-medium text-accent-line">{tr('intake.thePlannerAdvisesThis')}</span>{' '}<bdi>{report.advises?.why}</bdi></p>}
        </div>
        <Button className="mt-auto" variant={advised && view.choice === null ? 'default' : 'outline'}
          disabled={choose.isPending || (card.needs && structure === undefined)}
          onClick={() => choose.mutate({ choice: card.choice, structure: card.needs ? structure : undefined })}>
          {chosen ? tr('intake.chosen') : tr('intake.choose', { toLowerCase: CHOSEN[card.choice].toLowerCase() })}
        </Button>
      </li>
    })}</ul>
    {choose.error && <ErrorLine error={choose.error} />}
  </div>
}
