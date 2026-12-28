// One job: the side panel's browser. On the desktop it is a real one, over the place this leaves for
// it; in the plain web client a page cannot be shown here, and the panel says so.
import { capabilities } from '@/desktop'
import type { PanelProps } from '@/app/panels'
import { BrowserElsewhere } from './browser-elsewhere'
import { DesktopBrowser } from './desktop-browser'
import type { BrowserPanelState } from './open-in-browser'

export function BrowserPanel({ state, onState }: PanelProps<BrowserPanelState>) {
  return capabilities.browser
    ? <DesktopBrowser ask={state?.ask} taken={() => onState(undefined)} />
    : <BrowserElsewhere ask={state?.ask} />
}
