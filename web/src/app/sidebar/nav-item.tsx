// One job: the sidebar's section headings and the rows that open to more rows.
import { cn } from 'cn'
import { ChevronRight, type LucideIcon } from 'lucide-react'
import { useState, type ReactNode } from 'react'
import { navIcon, navRow } from './nav-row'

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
