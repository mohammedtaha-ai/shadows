// One job: how a row of the sidebar looks, whatever part of the app fills it.
import { cn } from 'cn'

export const navRow = (selected = false) => cn(
  'group/row flex h-8 w-full min-w-0 items-center gap-2 rounded-lg px-2 text-start text-[13px] outline-none transition-colors focus-visible:ring-3 focus-visible:ring-ring/50 pointer-coarse:h-10',
  selected ? 'bg-sidebar-selected font-medium text-accent-foreground' : 'text-muted-foreground hover:bg-sidebar-accent hover:text-sidebar-foreground',
)
/** The same row, for a Link that marks itself. */
export const navLink = cn(navRow(), 'aria-[current=page]:bg-sidebar-selected aria-[current=page]:font-medium aria-[current=page]:text-accent-foreground')
export const navIcon = 'size-4 shrink-0'
