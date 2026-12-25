// One job: how far a project's design has come: idea, vision, map, roadmap, plans.
import { cn } from 'cn'
import { Link } from '@tanstack/react-router'
import { Check } from 'lucide-react'
import type { components } from '@/api/schema'
import { useMessages } from '@/i18n'
import { projectMessages } from './messages'
import { useSettingNames } from '@/app/setting-names'

type Stage = components['schemas']['Stage']
const STAGES: { id: Stage; label: 'stageIdea' | 'stageVision' | 'stageMap' | 'stageRoadmap' | 'stagePlans'; page: 'vision' | 'map' | 'roadmap' | 'plans' }[] = [
  { id: 'idea', label: 'stageIdea', page: 'vision' },
  { id: 'vision', label: 'stageVision', page: 'vision' },
  { id: 'map', label: 'stageMap', page: 'map' },
  { id: 'roadmap', label: 'stageRoadmap', page: 'roadmap' },
  { id: 'plans', label: 'stagePlans', page: 'plans' },
]
const indexOf = (stage: Stage | undefined) => STAGES.findIndex(entry => entry.id === stage)

/** The stage in one thin line, for a card; `unread` says it is missing because its read failed. */
export function StageLine({ stage, unread = false }: { stage: Stage | undefined; unread?: boolean }) {
  const t = useMessages(projectMessages)
  const at = indexOf(stage)
  return (
    <div className="flex items-center gap-2.5">
      <div aria-hidden className="flex flex-1 gap-1">
        {STAGES.map((entry, index) => <span key={entry.id} className={cn('h-1 flex-1 rounded-full', index <= at ? 'bg-accent-line' : 'bg-border')} />)}
      </div>
      <span className="min-w-16 text-end text-2xs text-muted-foreground">{at >= 0 ? t(STAGES[at]!.label) : unread ? t('stageUnread') : '…'}</span>
    </div>
  )
}

/** The stages as steps, each leading to the page where its work is done. */
export function StageTrack({ projectId, stage, missing }: { projectId: string; stage: Stage; missing: readonly string[] }) {
  const names = useSettingNames()
  const t = useMessages(projectMessages)
  const at = indexOf(stage)
  return (
    <div className="space-y-2.5">
      <ol aria-label={t('stage')} className="flex overflow-x-auto rounded-xl border border-border bg-card p-1.5">
        {STAGES.map((entry, index) => (
          <li key={entry.id} aria-current={index === at ? 'step' : undefined} className="min-w-24 flex-1">
            <Link to="/projects/$projectId/workspace" params={{ projectId }} search={{ view: entry.page }}
              className={cn('flex items-center justify-center gap-2 rounded-lg px-2 py-2 text-[0.8125rem] outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring/50',
                index === at ? 'bg-accent font-semibold text-accent-foreground' : index < at ? 'text-foreground' : 'text-faint-foreground')}>
              <span className={cn('grid size-5 place-items-center rounded-full border text-2xs tabular-nums',
                index < at ? 'border-success/40 bg-success/15 text-success' : index === at ? 'border-accent-line text-accent-line' : 'border-border')}>
                {index < at ? <Check role="img" aria-label={t('done')} className="size-3" /> : index + 1}
              </span>
              {t(entry.label)}
            </Link>
          </li>
        ))}
      </ol>
      {missing.length > 0 && <p className="text-xs text-muted-foreground">{t('stillMissing')} <bdi>{names.lacking(missing)}</bdi></p>}
    </div>
  )
}
