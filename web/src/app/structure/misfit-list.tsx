// One job: what of the project a structure has no place for, one sentence each.

import type { Misfit } from '@/api/structures'
import { useMessages } from '@/i18n'
import { Sentence } from '../sentence'
import { structureMessages } from './messages'

/** The names a sentence holds, under the places it keeps for them. */
function names(misfit: Misfit): Record<string, string> {
  switch (misfit.what) {
    case 'missing_kind': case 'repeated_addition': return { kind: misfit.kind }
    case 'unknown_kind': return { title: misfit.title, kind: misfit.kind }
    case 'unknown_layer': case 'missing_layer': return { title: misfit.title, layer: misfit.layer }
    case 'unknown_rule': return { title: misfit.title, rule: misfit.rule }
    case 'added_rule': return { rule: misfit.rule, kind: misfit.kind }
    case 'unknown_exception': return { path: misfit.path, layer: misfit.to_layer }
  }
}

export function MisfitList({ label, misfits }: { label: string; misfits: readonly Misfit[] }) {
  const t = useMessages(structureMessages)
  if (misfits.length === 0) return null
  return (
    <div className="space-y-1 text-xs">
      <p className="text-warning">{label}</p>
      <ul className="list-disc space-y-0.5 ps-4 text-muted-foreground">
        {misfits.map((misfit, index) => <li key={index}><Sentence text={t(misfit.what)} values={names(misfit)} /></li>)}
      </ul>
    </div>
  )
}
