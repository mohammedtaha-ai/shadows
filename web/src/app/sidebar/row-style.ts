// One job: how every sidebar row looks, so links, buttons and menus line up.

import { cn } from 'cn'

/** A main destination: an icon, a label and room for one action at the end. */
export function navRow(active: boolean): string {
  return cn(
    'flex h-[2.0625rem] w-full min-w-0 items-center gap-2.25 rounded-lg px-2.5 text-start text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring/60 [&_svg]:shrink-0',
    active ? 'bg-accent text-accent-foreground' : 'text-sidebar-foreground hover:bg-foreground/6',
  )
}

/** A row inside a group: a conversation, a plan or one of a project's tools. */
export function listRow(active: boolean): string {
  return cn(
    'flex h-8 w-full min-w-0 items-center gap-2 rounded-lg px-2.5 text-start text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring/60 [&_svg]:shrink-0',
    active ? 'bg-accent text-accent-foreground' : 'text-sidebar-foreground/90 hover:bg-foreground/6 hover:text-sidebar-foreground',
  )
}
