// One job: how far a project's design has come: idea, vision, map, roadmap, plans.
import { Rich, tr } from '@/i18n'
import { cn } from 'cn'
import { Link } from '@tanstack/react-router'
import { Check } from 'lucide-react'
import type { components } from '@/api/schema'

type Stage = components['schemas']['Stage']
const STAGES: { id: Stage; label: string; page: 'vision' | 'galaxy' | 'roadmap' | 'plans' }[] = [
  { id: 'idea', label: tr('project.idea'), page: 'vision' },
  { id: 'vision', label: tr('project.vision'), page: 'vision' },
  { id: 'map', label: tr('project.map'), page: 'galaxy' },
  { id: 'roadmap', label: tr('project.roadmap'), page: 'roadmap' },
  { id: 'plans', label: tr('project.plans'), page: 'plans' },
]
const indexOf = (stage: Stage | undefined) => STAGES.findIndex(entry => entry.id === stage)

/** The stage in one thin line, for a card. */
export function StageLine({ stage }: { stage: Stage | undefined }) {
  const at = indexOf(stage)
  return (
    <div className="flex items-center gap-2.5">
      <div aria-hidden className="flex flex-1 gap-1">
        {STAGES.map((entry, index) => <span key={entry.id} className={cn('h-1 flex-1 rounded-full', index <= at ? 'bg-accent-line' : 'bg-border')} />)}
      </div>
      <span className="w-16 text-end text-2xs text-muted-foreground">{STAGES[at]?.label ?? '…'}</span>
    </div>
  )
}

/** The stages as steps, each leading to the page where its work is done. */
export function StageTrack({ projectId, stage, missing }: { projectId: string; stage: Stage; missing: readonly string[] }) {
  const at = indexOf(stage)
  return (
    <div className="space-y-2.5">
      <ol aria-label={tr('project.stage')} className="flex overflow-x-auto rounded-xl border border-border bg-card p-1.5">
        {STAGES.map((entry, index) => (
          <li key={entry.id} aria-current={index === at ? 'step' : undefined} className="min-w-24 flex-1">
            <Link {...(entry.page === 'galaxy'
              ? { to: '/projects/$projectId/galaxy' as const, params: { projectId } }
              : { to: '/projects/$projectId/workspace' as const, params: { projectId }, search: { view: entry.page } })}
              className={cn('flex items-center justify-center gap-2 rounded-lg px-2 py-2 text-[13px] outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring/50',
                index === at ? 'bg-accent font-semibold text-accent-foreground' : index < at ? 'text-foreground' : 'text-faint-foreground')}>
              <span className={cn('grid size-5 place-items-center rounded-full border text-2xs tabular-nums',
                index < at ? 'border-success/40 bg-success/15 text-success' : index === at ? 'border-accent-line text-accent-line' : 'border-border')}>
                {index < at ? <Check aria-label={tr('project.done')} className="size-3" /> : index + 1}
              </span>
              {entry.label}
            </Link>
          </li>
        ))}
      </ol>
      {missing.length > 0 && <p className="text-xs text-muted-foreground"><Rich text="project.stillMissingHere" values={{ missing: missing.join(', ') }} parts={{ bdi: <bdi /> }} /></p>}
    </div>
  )
}
