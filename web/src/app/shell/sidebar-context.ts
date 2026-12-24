import { createContext, useContext } from 'react'

export const SidebarShownContext = createContext(true)

/** Whether the sidebar is beside the page now; without it a page offers its neighbours itself. */
export function useSidebarShown(): boolean {
  return useContext(SidebarShownContext)
}
