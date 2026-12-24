
import { taskLabel } from '@/api/task-label'
import { Crosshair, X } from 'lucide-react'
import type { PlanTask } from '@/api/workflows'
import { useMessages } from '@/i18n'
import { conversationMessages } from './conversation-messages'

/** A task clicked in a card or the side panel, in the version and at the
 * revision the person was looking at. */
export interface PointedTask {
  readonly workflowId: string
  readonly revision: number
  readonly task: PlanTask
}

/** "T4 · Login screen ×" */
export function FocusChip({ pointed, onClear }: { pointed: PointedTask; onClear: () => void }) {
  const t = useMessages(conversationMessages)
  const { number, title } = pointed.task
  return (
    <div
      data-focus-chip
      className="inline-flex max-w-full items-center gap-1.5 rounded-full border border-accent-line/50 bg-accent-softer py-0.5 ps-2.5 pe-1 text-xs text-secondary-foreground"
    >
      <Crosshair aria-hidden className="size-3 shrink-0" />
      <span dir="auto" className="shrink-0 font-medium">
        {taskLabel(number)}
      </span>
      {' · '}
      <span dir="auto" className="truncate">
        {title}
      </span>
      <button
        type="button"
        onClick={onClear}
        aria-label={t('removeFocus')}
        className="rounded-full p-0.5 text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
      >
        <X className="size-3" />
      </button>
    </div>
  )
}
