// One job: opening an address in the side panel's browser, from anywhere on a project's page.
import { usePanels } from '@/app/panels/panels-context'

export const BROWSER_PANEL = 'browser'

export interface BrowserPanelState {
  /** An address to open, taken once. */
  readonly ask?: string
}

/** `const openInBrowser = useOpenInBrowser()`, then `openInBrowser('http://localhost:5173')`. In the
 * plain web client the panel offers the address in a new tab instead. */
export function useOpenInBrowser(): (url: string) => void {
  const { open } = usePanels()
  return url => open(BROWSER_PANEL, { ask: url } satisfies BrowserPanelState)
}
