import { createContext, useContext } from 'react'

export interface ShortcutActions {
  readonly next: () => void
  readonly today: () => void
  /** Opens the list of keys. */
  readonly list: () => void
}

export const ShortcutsContext = createContext<ShortcutActions | null>(null)

export function useShortcutActions(): ShortcutActions {
  const actions = useContext(ShortcutsContext)
  if (actions === null) throw new Error('the shortcuts are used outside the shell')
  return actions
}
