import { createContext, useContext, type Dispatch, type SetStateAction } from 'react'

export interface TopBarState {
  readonly slot: HTMLElement | null
  readonly setSlot: (slot: HTMLElement | null) => void
  /** How many open pages fill the bar themselves. */
  readonly claims: number
  readonly setClaims: Dispatch<SetStateAction<number>>
}

export const TopBarContext = createContext<TopBarState | null>(null)

export function useTopBarSlot(): TopBarState {
  const value = useContext(TopBarContext)
  if (value === null) throw new Error('the top bar is used outside the shell')
  return value
}
