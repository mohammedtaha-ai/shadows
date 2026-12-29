// One job: what every card of a drawing knows about the whole of it.
import { createContext, use } from 'react'
import type { GalaxyNode } from '@/api/galaxy'

export type Drawn = {
  projectId: string
  selected: string | null
  /** The pressed or pointed-at node and what it links to; null lights nothing. */
  lit: ReadonlySet<string> | null
  /** What the pointer or the selection rests on: its lines are drawn strong. */
  focus: string | null
  faded: (node: GalaxyNode) => boolean
  hover: (id: string | null) => void
  select: (id: string) => void
  open: (id: string) => void
}

export const DrawnContext = createContext<Drawn | null>(null)
export const useDrawn = () => use(DrawnContext)!
