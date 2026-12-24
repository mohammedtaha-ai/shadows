// One job: a build state as an icon and a label.
import { CircleCheck, CircleHelp, CircleSlash, Hourglass, TriangleAlert, type LucideIcon } from 'lucide-react'
import type { BuildState } from '@/api/project-state'
import { useMessages } from '@/i18n'
import { projectStateMessages } from './messages'

const STATES = {
  planned: { Icon: Hourglass, label: 'buildPlanned' },
  built: { Icon: CircleCheck, label: 'buildBuilt' },
  gap: { Icon: TriangleAlert, label: 'buildGap' },
  unchecked: { Icon: CircleHelp, label: 'buildUnchecked' },
  removed: { Icon: CircleSlash, label: 'buildRemoved' },
} as const satisfies Record<BuildState, { Icon: LucideIcon; label: string }>

export function StateBadge({ state }: { state: BuildState }) {
  const t = useMessages(projectStateMessages)
  const { Icon, label } = STATES[state]
  return (
    <span data-element-state={state} className="inline-flex items-center gap-1 text-xs text-muted-foreground">
      <Icon aria-hidden className="size-3.5" />
      {t(label)}
    </span>
  )
}
