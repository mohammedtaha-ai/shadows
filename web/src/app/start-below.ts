// One job: what a page puts under a new session's box, handed past the draft that draws the box.

import { createContext, type ReactNode } from 'react'

export interface Below {
  readonly lists: ReactNode
  /** It holds rows to read now, so the box stands near the top and leaves them the page. Without a
   * word on it the box stands where it does with nothing under it. */
  readonly raised?: boolean
}

/** Null where nothing ever stands under the box. */
export const StartBelow = createContext<Below | null>(null)
