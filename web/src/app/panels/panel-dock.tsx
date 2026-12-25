// One job: the side panel beside any page of a project: its tabs, the "+" that adds one, and the panel shown.
import { cn } from 'cn'
import { ChevronRight, Plus, X } from 'lucide-react'
import { Suspense, useEffect, useId, useRef, useState } from 'react'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { SkeletonContent } from '@/components/ui/skeleton'
import { PanelDivider } from './panel-divider'
import { usePanels } from './panels-context'
import { PANELS } from './registry'
import { useLocale, useMessages } from '@/i18n'
import { panelsMessages } from './messages'

const WIDTH_KEY = 'shadows.panels.width'
const MIN = 320
const MAX = 960
/** What the page keeps beside the panel: enough for a composer and its message column. */
const PAGE = 420

function readWidth(): number | null {
  try {
    const width = Number(localStorage.getItem(WIDTH_KEY))
    return Number.isFinite(width) && width >= MIN ? width : null
  } catch { return null }
}

/** `available` is the width the page and the panel share; null before it is measured. */
export function PanelDock({ available }: { available: number | null }) {
  const t = useMessages(panelsMessages)
  const { context, offered, layout, narrow, open, closeTab, setState, close } = usePanels()
  const { direction } = useLocale()
  const id = useId()
  const panel = useRef<HTMLElement>(null)
  const [preferred, setPreferred] = useState<number | null>(readWidth)
  const [menuOpen, setMenuOpen] = useState(false)
  const max = Math.max(MIN, Math.min(MAX, (available ?? 1180) - PAGE))
  const width = Math.max(MIN, Math.min(max, preferred ?? Math.round((available ?? 1000) * 0.42)))
  useEffect(() => {
    if (layout.open && narrow && panel.current?.contains(document.activeElement) === false) panel.current.focus()
  }, [layout.open, narrow])
  if (!layout.open || context === undefined) return null

  const resize = (next: number) => {
    setPreferred(next)
    try { localStorage.setItem(WIDTH_KEY, String(next)) } catch { /* Lasts until the reload. */ }
  }
  const entry = (tab: string) => PANELS.find(candidate => candidate.id === tab)!
  const { tabs, active } = layout
  const choices = (compact: boolean) => offered.filter(panel => !compact || !tabs.includes(panel.id)).map(({ id: tab, title, icon: Icon }) => (
    <button key={tab} type="button" onClick={() => { setMenuOpen(false); open(tab) }}
      className={cn('flex w-full items-center gap-2.5 rounded-lg px-2.5 text-start text-sm outline-none hover:bg-accent hover:text-accent-foreground focus-visible:ring-3 focus-visible:ring-ring/50',
        compact ? 'py-1.5' : 'border border-border bg-card py-3')}>
      <Icon className="size-4 text-muted-foreground" aria-hidden /> {t(title)}
      {!compact && <ChevronRight className="ms-auto size-3.5 text-faint-foreground rtl:-scale-x-100" aria-hidden />}
    </button>
  ))
  const addable = choices(true)
  const shown = tabs.filter(tab => tab === active || entry(tab).keepMounted === true)

  return (
    <>
      {!narrow && <PanelDivider width={width} min={MIN} max={max} onWidthChange={resize} />}
      <aside ref={panel} tabIndex={-1} aria-label={t('sidePanel')} style={narrow ? undefined : { width }}
        className={cn('flex min-h-0 max-w-full shrink-0 flex-col bg-background focus:outline-none', narrow && 'w-full')}
        onKeyDown={event => {
          if (event.key !== 'Escape' || event.defaultPrevented || menuOpen) return
          event.preventDefault()
          close()
        }}
      >
        <div className="flex h-11.25 shrink-0 items-center gap-1 px-2">
          {tabs.length > 0 && (
            <div role="tablist" aria-label={t('tabs')} className="flex min-w-0 items-center gap-0.5 overflow-x-auto [scrollbar-width:none]">
              {tabs.map((tab, index) => {
                const { title, icon: Icon } = entry(tab)
                return (
                  <div key={tab} role="presentation" className={cn(
                    'group/tab flex shrink-0 items-center rounded-lg text-muted-foreground hover:text-foreground',
                    active === tab && 'bg-accent text-accent-foreground',
                  )}>
                    <button type="button" role="tab" id={`${id}-${tab}`} aria-controls={`${id}-${tab}-panel`}
                      aria-selected={active === tab} tabIndex={active === tab ? 0 : -1}
                      className="flex items-center gap-1.5 rounded-lg py-1.5 ps-2.5 text-xs font-medium outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
                      onClick={() => open(tab)}
                      onKeyDown={event => {
                        const next = event.key === 'Home' ? tabs[0] : event.key === 'End' ? tabs.at(-1)
                          : event.key === (direction === 'rtl' ? 'ArrowLeft' : 'ArrowRight') ? tabs[(index + 1) % tabs.length]
                          : event.key === (direction === 'rtl' ? 'ArrowRight' : 'ArrowLeft') ? tabs[(index + tabs.length - 1) % tabs.length] : undefined
                        if (next === undefined) return
                        event.preventDefault()
                        open(next)
                        document.getElementById(`${id}-${next}`)?.focus()
                      }}
                    ><Icon className="size-3.5 shrink-0" aria-hidden /> {t(title)}</button>
                    <button type="button" aria-label={t('closeTab', { title: t(title) })} onClick={() => closeTab(tab)}
                      className={cn('mx-0.5 grid size-5 shrink-0 place-items-center rounded outline-none hover:bg-background/60 focus-visible:opacity-100 focus-visible:ring-2 focus-visible:ring-ring/50 pointer-coarse:opacity-100',
                        active === tab ? 'opacity-70' : 'opacity-0 group-hover/tab:opacity-70')}
                    ><X className="size-3" aria-hidden /></button>
                  </div>
                )
              })}
            </div>
          )}
          {tabs.length > 0 && addable.length > 0 && (
            <Popover open={menuOpen} onOpenChange={setMenuOpen}>
              <PopoverTrigger aria-label={t('addTab')} className="grid size-7 shrink-0 place-items-center rounded-md text-muted-foreground hover:bg-accent hover:text-accent-foreground">
                <Plus className="size-4" aria-hidden />
              </PopoverTrigger>
              <PopoverContent align="start" className="w-48 p-1">{addable}</PopoverContent>
            </Popover>
          )}
          {tabs.length === 0 && <h2 className="px-1.5 text-sm font-medium">{t('openBeside')}</h2>}
          <button type="button" aria-label={t('closePanel')} onClick={close}
            className="ms-auto grid size-7 shrink-0 place-items-center rounded-md text-muted-foreground hover:bg-accent hover:text-accent-foreground"
          ><X className="size-4" aria-hidden /></button>
        </div>
        {active === null && <div aria-label={t('available')} className="space-y-1.5 overflow-y-auto p-4">{choices(false)}</div>}
        {shown.map(tab => {
          const { component: Content } = entry(tab)
          return (
            <div key={tab} role="tabpanel" id={`${id}-${tab}-panel`} aria-labelledby={`${id}-${tab}`} hidden={tab !== active}
              className={cn('min-h-0 flex-1 flex-col', tab === active && 'flex')}>
              <Suspense fallback={<SkeletonContent label={t('opening')} className="p-4" />}>
                <Content context={context} state={layout.state[tab]} onState={next => setState(tab, next)} />
              </Suspense>
            </div>
          )
        })}
      </aside>
    </>
  )
}
