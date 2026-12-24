// One job: one folded part of the Activity panel, and the rows inside it.
import { cn } from 'cn'
import { ChevronRight, type LucideIcon } from 'lucide-react'
import { useId, type ReactNode } from 'react'
import { panelVariants } from '@/components/ui/panel'

/** What the person opened or closed; a part they never touched follows what it holds. */
export interface Folds {
  readonly chosen: Readonly<Record<string, boolean>>
  choose(id: string, open: boolean): void
}

export function Section({ id, title, icon: Icon, folds, holds, summary, children }: {
  id: string
  title: string
  icon: LucideIcon
  folds: Folds
  /** Whether there is anything to show: an empty part stays folded. */
  holds: boolean
  summary?: ReactNode
  children: ReactNode
}) {
  const body = useId()
  const open = folds.chosen[id] ?? holds
  return (
    <section aria-label={title} className={cn(panelVariants({ size: 'sm' }), 'overflow-hidden p-0')}>
      <h2>
        <button type="button" aria-expanded={open} aria-controls={body} onClick={() => folds.choose(id, !open)}
          className="flex w-full items-center gap-2.5 px-3 py-2.5 text-start outline-none hover:bg-muted/50 focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:ring-inset">
          <Icon aria-hidden className={cn('size-4 shrink-0', holds ? 'text-accent-line' : 'text-faint-foreground')} />
          <span className="text-[13px] font-semibold">{title}</span>
          <span className="ms-auto min-w-0 truncate text-xs text-muted-foreground tabular-nums">{summary}</span>
          <ChevronRight aria-hidden className={cn('size-3.5 shrink-0 text-faint-foreground transition-transform', open && 'rotate-90')} />
        </button>
      </h2>
      <div id={body} hidden={!open} className="border-t border-border/70">{open && children}</div>
    </section>
  )
}

export const Rows = ({ children }: { children: ReactNode }) => <ul className="divide-y divide-border/60">{children}</ul>

/** The one quiet line of a part that holds nothing, or a link under its rows. */
export const Quiet = ({ children }: { children: ReactNode }) => <p className="px-3 py-2.5 text-xs text-muted-foreground">{children}</p>

export const quietLink = 'font-medium text-accent-line underline-offset-4 hover:underline'

/** A row, or the part of one, that opens something. */
export const rowButton = 'flex w-full min-w-0 items-center gap-2.5 px-3 py-2 text-start outline-none hover:bg-muted/60 focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:ring-inset'

export function Counts({ added, removed }: { added: number; removed: number }) {
  return (
    <span dir="ltr" className="shrink-0 font-mono text-xs tabular-nums">
      <span className="text-success">+{added}</span> <span className="text-destructive-foreground">−{removed}</span>
    </span>
  )
}
