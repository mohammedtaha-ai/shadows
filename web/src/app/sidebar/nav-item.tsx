// One job: how a row, a section heading and a fold of the sidebar look, whatever part of the app fills it.
import { cn } from 'cn'
import { ChevronRight, type LucideIcon } from 'lucide-react'
import { useState, type ReactNode } from 'react'

export const navRow = (selected = false) => cn(
  'group/row flex h-8 w-full min-w-0 items-center gap-2 rounded-lg px-2 text-start text-[13px] outline-none transition-colors focus-visible:ring-3 focus-visible:ring-ring/50 pointer-coarse:h-10',
  selected ? 'bg-accent font-medium text-accent-foreground' : 'text-muted-foreground hover:bg-sidebar-accent hover:text-sidebar-foreground',
)
/** The same row, for a Link that marks itself. */
export const navLink = cn(navRow(), 'aria-[current=page]:bg-accent aria-[current=page]:font-medium aria-[current=page]:text-accent-foreground')
export const navIcon = 'size-4 shrink-0'

export function NavHeading({ children, action }: { children: ReactNode; action?: ReactNode }) {
  return <div className="flex h-7 items-center justify-between ps-2 pe-0.5">
    <h2 className="text-xs font-medium text-faint-foreground">{children}</h2>{action}
  </div>
}

/** A row that opens to more rows. Opened and closed by the person; until then, `open` says. */
export function NavFold({ label, icon: Icon, open: suggested, quiet, count, children }: {
  label: string; icon?: LucideIcon; open: boolean; quiet?: boolean; count?: number; children: ReactNode
}) {
  const [chosen, setChosen] = useState<boolean | null>(null)
  const [wasSuggested, setWasSuggested] = useState(suggested)
  if (wasSuggested !== suggested) {
    // Going to a page inside a fold opens it, even one the person had closed.
    setWasSuggested(suggested)
    if (suggested) setChosen(null)
  }
  const open = chosen ?? suggested
  return <div>
    <button type="button" aria-expanded={open} onClick={() => setChosen(!open)} className={cn(navRow(), quiet && 'text-xs text-faint-foreground')}>
      {Icon && <Icon aria-hidden className={navIcon} />}
      <span className="min-w-0 flex-1 truncate">{label}</span>
      {count !== undefined && <span className="text-xs text-faint-foreground tabular-nums">{count}</span>}
      <ChevronRight aria-hidden className={cn('size-3.5 shrink-0 text-faint-foreground transition-transform', open && 'rotate-90')} />
    </button>
    {open && <div className={cn(Icon && 'ms-[15px] border-s border-sidebar-border/80 ps-1.5', 'my-0.5')}>{children}</div>}
  </div>
}
