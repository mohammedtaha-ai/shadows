// One job: the one bar over every page. A page may fill its middle; otherwise it says where the person is.
import { cn } from 'cn'
import { useLayoutEffect, useMemo, useState, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { PanelRight } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { usePanels } from '@/app/panels'
import { SidebarToggle } from '@/app/sidebar'
import { Ltr, useMessages } from '@/i18n'
import { Breadcrumbs } from './breadcrumbs'
import { shellMessages } from './messages'
import { TopBarContext, useTopBarSlot } from './top-bar-context'

export function TopBarProvider({ children }: { children: ReactNode }) {
  const [slot, setSlot] = useState<HTMLElement | null>(null)
  const [claims, setClaims] = useState(0)
  const value = useMemo(() => ({ slot, setSlot, claims, setClaims }), [slot, claims])
  return <TopBarContext.Provider value={value}>{children}</TopBarContext.Provider>
}

/** The sidebar's button stands in the bar while the sidebar is away, so no page has to make room for it. */
export function TopBar({ sidebarShown, onShowSidebar }: { sidebarShown: boolean; onShowSidebar: () => void }) {
  const { setSlot, claims } = useTopBarSlot()
  const { offered, layout, toggle, toggleRef } = usePanels()
  const t = useMessages(shellMessages)
  const start = sidebarShown ? 'ps-4.75' : 'ps-2'
  return (
    <div data-top-bar className={cn('flex min-h-11.25 shrink-0 items-center gap-1.5 bg-background pe-2.5', !sidebarShown && 'ps-2.5')}>
      {!sidebarShown && <SidebarToggle shown={false} onToggle={onShowSidebar} />}
      <div ref={setSlot} className={claims > 0 ? cn('flex min-w-0 flex-1 items-center', start) : 'hidden'} />
      {claims === 0 && <div className={cn('min-w-0 flex-1', start)}><Breadcrumbs /></div>}
      {offered.length > 0 && (
        <Tooltip>
          <TooltipTrigger render={
            <Button ref={toggleRef} variant="ghost" size="icon-sm" aria-label={t('sidePanel')} aria-expanded={layout.open} onClick={toggle}>
              <PanelRight aria-hidden className="size-4.5 rtl:-scale-x-100" />
            </Button>
          } />
          <TooltipContent side="bottom">{t('sidePanel')} · <Ltr>Ctrl+Alt+B</Ltr></TooltipContent>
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
