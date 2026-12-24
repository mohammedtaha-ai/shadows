// One job: the sidebar's rows that open to more rows.
import { cn } from 'cn'
import { ChevronRight, type LucideIcon } from 'lucide-react'
import { useId, useState, type ReactNode } from 'react'
import { listRow } from './row-style'

/** A row that opens to more rows. Opened and closed by the person; until then, `open` says. */
export function NavFold({ label, icon: Icon, open: suggested, count, children }: {
  label: string; icon?: LucideIcon; open: boolean; count?: number; children: ReactNode
}) {
  const id = useId()
  const [chosen, setChosen] = useState<boolean | null>(null)
  const [wasSuggested, setWasSuggested] = useState(suggested)
  if (wasSuggested !== suggested) {
    // Going to a page inside a fold opens it, even one the person had closed.
    setWasSuggested(suggested)
    if (suggested) setChosen(null)
  }
  const open = chosen ?? suggested
  return (
    <div>
      <button type="button" aria-label={count === undefined ? undefined : `${label} (${count})`} aria-expanded={open} aria-controls={id} onClick={() => setChosen(!open)}
        className={cn(listRow(false), Icon === undefined && 'text-xs text-muted-foreground')}>
        {Icon && <Icon aria-hidden className="size-4 text-muted-foreground" />}
        <span className="min-w-0 truncate">{label}</span>
        {count !== undefined && <span className="text-xs text-muted-foreground tabular-nums">{count}</span>}
        <ChevronRight aria-hidden className={cn('size-3.5 shrink-0 text-muted-foreground transition-transform duration-150 motion-reduce:transition-none', open ? 'rotate-90' : 'rtl:-scale-x-100')} />
      </button>
      <div id={id} role="group" aria-label={label} className={cn(Icon && 'ps-4')}>{open && children}</div>
    </div>
  )
}
