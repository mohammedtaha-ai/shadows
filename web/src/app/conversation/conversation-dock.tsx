import { ChevronRight, PanelsTopLeft, Plus, SquareTerminal, Workflow, X } from 'lucide-react'
import { useEffect, useId, useRef, useState, type ReactNode } from 'react'
import { cn } from 'cn'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { DockDivider } from './dock-divider'

export type ConversationDockTab = 'plans' | 'executors' | 'mockups'

export type ConversationDockState = {
  open: boolean
  tabs: readonly ConversationDockTab[]
  active: ConversationDockTab | null
}

const TOOLS = {
  plans: { label: 'Plans', icon: Workflow },
  executors: { label: 'Executors', icon: SquareTerminal },
  mockups: { label: 'Mockups', icon: PanelsTopLeft },
} as const
const TOOL_TABS: readonly ConversationDockTab[] = ['plans', 'executors', 'mockups']

function openDockTab(state: ConversationDockState, tab: ConversationDockTab): ConversationDockState {
  return { open: true, tabs: state.tabs.includes(tab) ? state.tabs : [...state.tabs, tab], active: tab }
}

export function ConversationDock({
  state, onStateChange, children, containerWidth, narrow, suspended, onClose, mockupsOnly,
}: {
  state: ConversationDockState
  mockupsOnly?: boolean
  onStateChange: (next: ConversationDockState) => void
  children: (layout: { narrow: boolean }) => ReactNode
  containerWidth: number | null
  narrow: boolean
  suspended: boolean
  onClose: () => void
}) {
  const id = useId()
  const panel = useRef<HTMLElement>(null)
  const [preferredWidth, setPreferredWidth] = useState<number | null>(null)
  const [menuOpen, setMenuOpen] = useState(false)
  const visible = state.open && !suspended
  const min = 320
  const max = containerWidth === null ? 760 : Math.min(760, containerWidth - 360 - 8)
  const width = Math.max(min, Math.min(max, preferredWidth ?? Math.round((containerWidth ?? 1000) * 0.46)))
  useEffect(() => {
    if (visible && narrow) panel.current?.focus()
  }, [visible, narrow])
  const [active, tabs] = [state.active, state.tabs]
  const open = (tab: ConversationDockTab) => {
    setMenuOpen(false)
    onStateChange(openDockTab(state, tab))
  }
  const close = (tab: ConversationDockTab) => {
    const remaining = tabs.filter(candidate => candidate !== tab)
    onStateChange({ ...state, tabs: remaining, active: active === tab ? remaining[0] ?? null : active })
  }
  const toolButtons = () => TOOL_TABS.filter(tab => !mockupsOnly || tab === 'mockups').map(tab => {
    const { label, icon: Icon } = TOOLS[tab]
    return (
      <button key={tab} type="button" onClick={() => open(tab)}
        className="flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-start text-sm hover:bg-muted"
      >
        <Icon className="size-4 text-accent-line" aria-hidden /> {label}
        <ChevronRight className="ms-auto size-3.5 text-muted-foreground" aria-hidden />
      </button>
    )
  })

  if (!visible) return null
  return (
    <>
    {!narrow && <DockDivider width={width} min={min} max={max} onWidthChange={setPreferredWidth} />}
    <aside ref={panel} tabIndex={-1} aria-label="Conversation side panel"
      className={cn('flex min-h-0 w-[46%] max-w-full shrink-0 flex-col bg-card focus:outline-none', narrow && 'w-full')}
      style={narrow || containerWidth === null ? undefined : { width }}
      onKeyDown={event => {
        if (event.key !== 'Escape' || event.defaultPrevented || menuOpen) return
        event.preventDefault()
        onClose()
      }}
    >
      <div className="flex min-h-10 shrink-0 items-center gap-1 border-b border-border px-2">
        {tabs.length !== 0 && (
          <div role="tablist" aria-label="Side panel tabs" className="flex min-w-0 items-center gap-1">
            {tabs.map((tab, index) => {
              const { label, icon: Icon } = TOOLS[tab]
              return (
                <div key={tab} role="presentation" className={cn(
                  'flex min-w-0 items-center rounded-md text-muted-foreground', active === tab && 'bg-accent/25 text-foreground',
                )}>
                  <button type="button" role="tab" id={`${id}-${tab}`} aria-controls={`${id}-panel`}
                    aria-selected={active === tab} tabIndex={active === tab ? 0 : -1}
                    className="flex min-w-0 items-center gap-1.5 rounded-md px-2 py-1.5 text-xs"
                    onClick={() => open(tab)}
                    onKeyDown={event => {
                      const next = event.key === 'Home' ? tabs[0] : event.key === 'End' ? tabs.at(-1)
                        : event.key === 'ArrowRight' ? tabs[(index + 1) % tabs.length]
                        : event.key === 'ArrowLeft' ? tabs[(index + tabs.length - 1) % tabs.length] : undefined
                      if (next === undefined) return
                      event.preventDefault()
                      open(next)
                      document.getElementById(`${id}-${next}`)?.focus()
                    }}
                  >
                    <Icon className="size-3.5 shrink-0" aria-hidden /> <span className="truncate">{label}</span>
                  </button>
                  <button type="button" aria-label={`Close ${label} tab`} onClick={() => close(tab)}
                    className="me-1 grid size-6 shrink-0 place-items-center rounded hover:bg-muted"
                  ><X className="size-3" aria-hidden /></button>
                </div>
              )
            })}
          </div>
        )}
        <Popover open={menuOpen} onOpenChange={setMenuOpen}>
          <PopoverTrigger aria-label="Add side panel tab" className="grid size-8 shrink-0 place-items-center rounded-md hover:bg-muted">
            <Plus className="size-4" aria-hidden />
          </PopoverTrigger>
          <PopoverContent align="start" className="w-44 p-1">{toolButtons()}</PopoverContent>
        </Popover>
        <button type="button" aria-label="Close side panel"
          className="ms-auto grid size-8 shrink-0 place-items-center rounded-md text-muted-foreground hover:bg-muted"
          onClick={onClose}
        ><X className="size-4" aria-hidden /></button>
      </div>
      {active === null ? (
        <div aria-label="Available side panel tools" className="grid min-h-0 flex-1 place-items-center px-4">
          <div className="w-full max-w-56 space-y-1">{toolButtons()}</div>
        </div>
      ) : (
        <div role="tabpanel" id={`${id}-panel`} aria-labelledby={`${id}-${active}`} className="flex min-h-0 flex-1 flex-col">
          {children({ narrow })}
        </div>
      )}
    </aside>
    </>
  )
}
