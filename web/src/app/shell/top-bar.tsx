// One job: the one bar over every page. A page may fill its middle; otherwise it says where the person is.
import { tr } from '@/i18n'
import { useLayoutEffect, useMemo, useState, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { PanelRight } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { usePanels } from '@/app/panels'
import { SidebarToggle } from '@/app/sidebar'
import { Breadcrumbs } from './breadcrumbs'
import { TopBarContext, useTopBarSlot } from './top-bar-context'

export function TopBarProvider({ children }: { children: ReactNode }) {
  const [slot, setSlot] = useState<HTMLElement | null>(null)
  const [claims, setClaims] = useState(0)
  const value = useMemo(() => ({ slot, setSlot, claims, setClaims }), [slot, claims])
  return <TopBarContext.Provider value={value}>{children}</TopBarContext.Provider>
}

export function TopBar({ sidebarShown, onShowSidebar }: { sidebarShown: boolean; onShowSidebar: () => void }) {
  const { setSlot, claims } = useTopBarSlot()
  const { offered, layout, toggle, toggleRef } = usePanels()
  return (
    <div data-top-bar className="flex h-12 shrink-0 items-center gap-1.5 border-b border-border/70 bg-background/80 px-2.5 backdrop-blur-xl">
      {!sidebarShown && <SidebarToggle shown={false} onToggle={onShowSidebar} />}
      <div ref={setSlot} className={claims > 0 ? 'flex min-w-0 flex-1 items-center' : 'hidden'} />
      {claims === 0 && <div className="min-w-0 flex-1 px-1.5"><Breadcrumbs /></div>}
      {offered.length > 0 && (
        <Tooltip>
          <TooltipTrigger render={
            <Button ref={toggleRef} variant="ghost" size="icon" aria-label={tr('shell.sidePanel')} aria-expanded={layout.open}
              onClick={toggle} className="aria-expanded:bg-accent aria-expanded:text-accent-foreground">
              <PanelRight aria-hidden />
            </Button>
          } />
          <TooltipContent side="bottom">{tr('shell.sidePanelCtrlAltB')}</TooltipContent>
        </Tooltip>
      )}
    </div>
  )
}

/** Puts a page's own header in the shell's bar, in place of the breadcrumb. */
export function TopBarContent({ children }: { children: ReactNode }) {
  const { slot, setClaims } = useTopBarSlot()
  useLayoutEffect(() => {
    setClaims(count => count + 1)
    return () => setClaims(count => count - 1)
  }, [setClaims])
  return slot === null ? null : createPortal(children, slot)
}
