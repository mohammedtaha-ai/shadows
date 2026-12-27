// One job: a build state as an icon and a label.
import { tr } from '@/i18n'
import { CircleCheck, CircleHelp, CircleSlash, Hourglass, TriangleAlert, type LucideIcon } from 'lucide-react'
import type { BuildState } from '@/api/project-state'

const STATES: Record<BuildState, { Icon: LucideIcon; label: string }> = {
  planned: { Icon: Hourglass, label: tr('projectState.planned') },
  built: { Icon: CircleCheck, label: tr('projectState.built') },
  gap: { Icon: TriangleAlert, label: tr('projectState.gap') },
  unchecked: { Icon: CircleHelp, label: tr('projectState.unchecked') },
  removed: { Icon: CircleSlash, label: tr('projectState.removed') },
}

export function StateBadge({ state }: { state: BuildState }) {
  const { Icon, label } = STATES[state]
  return (
    <span data-element-state={state} className="inline-flex items-center gap-1 text-xs text-muted-foreground">
      <Icon aria-hidden className="size-3.5" />
      {label}
    </span>
  )
}
