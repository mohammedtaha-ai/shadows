// One job: the candidate structures side by side, counted against the code, and the picture of one.
import { Rich, tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { cn } from 'cn'
import { useState } from 'react'
import type { IntakeReport, StructureCandidate } from '@/api/intake'
import { structureQuery } from '@/api/structures'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { StructurePicture } from '../structures/picture'

/** Where the code of each layer is now, keyed as the picture asks: `part/layer`. */
function folders(candidate: StructureCandidate) {
  const at: Record<string, string[]> = {}
  for (const place of candidate.places) (at[place.layer.replace('.', '/')] ??= []).push(place.path)
  return at
}

export function Candidates({ report }: { report: IntakeReport }) {
  const fits = report.fits?.structure
  const [picked, setPicked] = useState<string | null>(null)
  const shown = report.candidates.find(c => c.structure === (picked ?? fits)) ?? report.candidates[0]
  if (shown === undefined) return null
  return <div className="space-y-3">
    {report.fits && <p dir="auto" className="max-w-3xl text-sm">{report.fits.why}</p>}
    <ul className={cn('grid gap-3', report.candidates.length > 1 && 'sm:grid-cols-2')}>
      {report.candidates.map(candidate => <li key={candidate.structure}
        className={cn('rounded-2xl border bg-card', candidate === shown ? 'border-accent-line/70' : 'border-border')}>
        <button type="button" aria-pressed={candidate === shown} onClick={() => setPicked(candidate.structure)}
          className="w-full space-y-2 rounded-2xl p-4 text-start outline-none focus-visible:ring-3 focus-visible:ring-ring/50">
          <span className="flex flex-wrap items-center gap-2">
            <bdi className="text-sm font-semibold">{candidate.name}</bdi>
            {candidate.structure === fits && <span className="rounded-full border border-accent-line/40 bg-accent/30 px-2 py-0.5 text-2xs font-semibold">{tr('intake.recommended')}</span>}
          </span>
          <span className="flex items-baseline gap-1.5">
            <span className={cn('text-2xl font-semibold tabular-nums', candidate.violations > 0 ? 'text-warning' : 'text-success')}>{candidate.violations}</span>
            <span className="text-xs text-muted-foreground">{candidate.violations === 1 ? tr('intake.importBreaksIt') : tr('intake.importsBreakIt')}</span>
          </span>
          <span aria-hidden className="block h-1.5 overflow-hidden rounded-full bg-muted">
            <span className="block h-full rounded-full bg-accent-line" style={{ width: `${candidate.files === 0 ? 0 : candidate.placed / candidate.files * 100}%` }} />
          </span>
          <span className="block text-xs text-muted-foreground">{tr('intake.speaksOfOf', { placed: candidate.placed, files: tr('intake.files', { count: candidate.files }) })}</span>
          {candidate.outside.length > 0 && <span className="block text-xs text-muted-foreground"><Rich text="intake.outsideIt" values={{ outside: candidate.outside.join(', ') }} parts={{ bdi: <bdi dir="ltr" className="font-mono text-2xs" /> }} /></span>}
        </button>
      </li>)}
    </ul>
    {shown.examples.length > 0 && <details className="rounded-xl border border-border bg-card px-4 py-2 text-xs">
      <summary className="cursor-pointer font-medium"><Rich text="intake.whatBreaks" values={{ shown: shown.name }} parts={{ bdi: <bdi /> }} /></summary>
      <ul className="space-y-1 py-2 text-muted-foreground">{shown.examples.map((example, i) => <li key={i} dir="auto">{example}</li>)}</ul>
    </details>}
    <Picture key={shown.structure} candidate={shown} />
  </div>
}

function Picture({ candidate }: { candidate: StructureCandidate }) {
  const detail = useQuery(structureQuery(candidate.structure, candidate.number))
  if (detail.error) return <ErrorLine error={detail.error} />
  if (!detail.data) return <SkeletonContent label={tr('intake.loadingThePicture')} layout="form" />
  return <StructurePicture content={detail.data.content} folders={folders(candidate)} label={tr('intake.picture', { candidate: candidate.name })} />
}
