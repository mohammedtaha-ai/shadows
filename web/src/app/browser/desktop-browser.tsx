import { useMessages } from '@/i18n'
import { browserMessages } from './messages'
import { cn } from 'cn'
import {
  ArrowLeft, ArrowRight, Bot, Camera, ExternalLink, Globe, MonitorSmartphone, MousePointer2, Plus, RotateCw, X,
} from 'lucide-react'
import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react'
import { offerToComposer, sendComposer } from '@/app/conversation'
import { closedTabs, nextMark, pictureBytes, pictureFile, useMarkEvents } from '@/app/page-marks'
import { browser, openExternal, type BrowserTab, type BrowserView, type PageMarked } from '@/desktop'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuGroup, DropdownMenuItem, DropdownMenuLabel, DropdownMenuRadioGroup,
  DropdownMenuRadioItem, DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { shortAddress, toAddress } from './address'
import { useBrowser } from './use-browser'
import { usePlacement } from './use-placement'

const DEVICES = [
  { id: 'fit', label: 'fitThePanel', width: null },
  { id: 'phone', label: 'phone', width: 390 },
  { id: 'tablet', label: 'tablet', width: 820 },
  { id: 'desktop', label: 'desktop', width: 1280 },
] as const
type Device = (typeof DEVICES)[number]['id']
const ZOOMS = [0.5, 0.67, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 2]

const PROBLEMS: Partial<Record<string, keyof typeof browserMessages.en>> = {
  browser_address_invalid: 'onlyWebAddressesOpenHere',
  browser_address_own: 'thatIsShadowsItselfItDoes',
  browser_tabs_full: 'closeATabFirstTwelveAre',
  browser_picture_failed: 'thePageGaveNoPictureTry',
  browser_tab_gone: 'thatTabIsClosed',
  no_message_box: 'openAConversationFirstMarksAnd',
}
const problemText = (reason: unknown): keyof typeof browserMessages.en => {
  const code = reason instanceof Error ? reason.message : String(reason)
  return PROBLEMS[code] ?? 'thePageCouldNotDoThat'
}

/** The shell's colours for what is drawn over the page, so both read as one. */
function shellColours(): Record<string, string> {
  const style = getComputedStyle(document.documentElement)
  const colour = (name: string) => style.getPropertyValue(`--${name}`).trim()
  return {
    line: colour('accent-line'), 'on-line': colour('primary-foreground'), card: colour('popover'), text: colour('foreground'),
    soft: colour('muted-foreground'), border: colour('border'), tint: colour('accent'),
  }
}

export function DesktopBrowser({ ask, taken }: { ask?: string; taken: () => void }) {
  const t = useMessages(browserMessages)
  const place = useRef<HTMLDivElement>(null)
  const [device, setDevice] = useState<Device>('fit')
  const [zoom, setZoom] = useState(1)
  const [problem, setProblem] = useState<keyof typeof browserMessages.en | null>(null)
  const [taking, setTaking] = useState(false)
  const [marking, setMarking] = useState<number | null>(null)
  const [still, setStill] = useState<string | null>(null)
  const view = useBrowser()
  const active = view?.tabs.find(tab => tab.id === view.active)
  const activeId = active?.id

  // A menu over the page shows its last picture beneath, for the page itself has to leave.
  const leaving = useCallback(async () => {
    if (activeId === undefined) return
    const picture = await Promise.race([browser.picture(activeId), new Promise<null>(done => { setTimeout(() => done(null), 200) })])
    if (picture === null) return
    const next = URL.createObjectURL(pictureBytes(picture.png))
    setStill(before => { if (before !== null) URL.revokeObjectURL(before); return next })
  }, [activeId])
  const width = DEVICES.find(entry => entry.id === device)!.width
  const hidden = usePlacement(place, { device: width, zoom }, active !== undefined, leaving)

  const attempt = (work: Promise<unknown>) => {
    setProblem(null)
    void work.catch(reason => setProblem(problemText(reason)))
  }
  const asked = useRef<string | undefined>(undefined)
  useEffect(() => {
    if (ask === undefined) { asked.current = undefined; return }
    if (asked.current === ask) return
    asked.current = ask
    const already = view?.tabs.find(tab => tab.url === ask || tab.url === `${ask}/`)
    if (view === null) { asked.current = undefined; return }
    void (already === undefined ? browser.open(ask) : browser.act(already.id, 'show')).catch(reason => setProblem(problemText(reason)))
    taken()
  }, [ask, view, taken])

  const go = (typed: string) => {
    const address = toAddress(typed)
    if (address === null) return
    attempt(active === undefined ? browser.open(address) : browser.navigate(active.id, address))
  }
  const picture = async () => {
    if (active === undefined || taking) return
    setTaking(true)
    setProblem(null)
    try {
      const { png } = await browser.picture(active.id)
      if (!offerToComposer({ text: '', images: [await pictureFile(png)] })) throw new Error('no_message_box')
    } catch (reason) { setProblem(problemText(reason)) } finally { setTaking(false) }
  }
  const toggleMarks = useCallback((tab: number, on: boolean) => {
    setProblem(null)
    void (on ? browser.changeMarks(tab, { kind: 'leave' }) : browser.mark(tab, shellColours(), nextMark()))
      .catch(reason => setProblem(problemText(reason)))
  }, [])
  useMarkEvents(useCallback((marked: PageMarked) => {
    setMarking(now => marked.on ? marked.tab : now === marked.tab ? null : now)
    if (marked.toggle) toggleMarks(marked.tab, marked.on)
    if (marked.send && !sendComposer()) setProblem(problemText('no_message_box'))
  }, [toggleMarks]))
  const open = view?.tabs.map(tab => tab.id).join()
  useEffect(() => { if (open !== undefined) closedTabs(open === '' ? [] : open.split(',').map(Number)) }, [open])
  const markingHere = activeId !== undefined && marking === activeId
  useEffect(() => {
    if (activeId === undefined) return
    const keydown = (event: KeyboardEvent) => {
      if (!event.ctrlKey || !event.shiftKey || event.code !== 'KeyS' || place.current?.offsetParent == null) return
      event.preventDefault()
      toggleMarks(activeId, markingHere)
    }
    window.addEventListener('keydown', keydown)
    return () => window.removeEventListener('keydown', keydown)
  }, [activeId, markingHere, toggleMarks])
  const [starting, setStarting] = useState(false)
  const start = starting || active === undefined

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      {view !== null && view.tabs.length > 0 && (
        <Tabs view={view} starting={starting} onShow={id => { setStarting(false); attempt(browser.act(id, 'show')) }}
          onClose={id => attempt(browser.act(id, 'close'))} onNew={() => setStarting(true)} />
      )}
      <div className="flex shrink-0 items-center gap-0.5 border-b border-border/70 px-2 py-1.5">
        <Tool label={t('back')} disabled={start || !active.canGoBack} onClick={() => active && attempt(browser.act(active.id, 'back'))}><ArrowLeft className="rtl:-scale-x-100" /></Tool>
        <Tool label={t('forward')} disabled={start || !active.canGoForward} onClick={() => active && attempt(browser.act(active.id, 'forward'))}><ArrowRight className="rtl:-scale-x-100" /></Tool>
        <Tool label={active?.loading ? t('stop') : t('reload')} disabled={start}
          onClick={() => active && attempt(browser.act(active.id, active.loading ? 'stop' : 'reload'))}>{active?.loading ? <X /> : <RotateCw />}</Tool>
        <Address key={start ? 'new' : active.id} url={start ? '' : active.url} loading={!start && active.loading} focus={start}
          onGo={typed => {
            if (!start) return go(typed)
            const address = toAddress(typed)
            if (address === null) return
            setStarting(false)
            attempt(browser.open(address))
          }} />
        <Tool label={markingHere ? t('stopMarkingEsc') : t('markThePageCtrlShiftS')} disabled={start} pressed={markingHere}
          onClick={() => { if (activeId !== undefined) toggleMarks(activeId, markingHere) }}><MousePointer2 /></Tool>
        <Tool label={t('pictureOfThePageToThe')} disabled={start || taking} onClick={() => void picture()}><Camera /></Tool>
        <DropdownMenu>
          <DropdownMenuTrigger render={<Button variant="ghost" size="icon-sm" aria-label={t('sizeAndZoom')} disabled={start} />}><MonitorSmartphone /></DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <DropdownMenuGroup>
              <DropdownMenuLabel>{t('pageWidth')}</DropdownMenuLabel>
              <DropdownMenuRadioGroup value={device} onValueChange={(next: Device) => setDevice(next)}>
                {DEVICES.map(entry => (
                  <DropdownMenuRadioItem key={entry.id} value={entry.id}>
                    {t(entry.label)}{entry.width !== null && <span className="ms-auto text-xs text-muted-foreground">{entry.width}</span>}
                  </DropdownMenuRadioItem>
                ))}
              </DropdownMenuRadioGroup>
            </DropdownMenuGroup>
            <DropdownMenuGroup>
              <DropdownMenuLabel>{t('zoom')}</DropdownMenuLabel>
              <div className="flex items-center gap-1 px-1 pb-1">
                <Button variant="ghost" size="icon-sm" aria-label={t('zoomOut')} disabled={width !== null || zoom === ZOOMS[0]}
                  onClick={() => setZoom(ZOOMS[ZOOMS.indexOf(zoom) - 1])}>−</Button>
                <span className="flex-1 text-center text-xs tabular-nums">{width === null ? `${Math.round(zoom * 100)}%` : t('fitsTheWidth')}</span>
                <Button variant="ghost" size="icon-sm" aria-label={t('zoomIn')} disabled={width !== null || zoom === ZOOMS.at(-1)}
                  onClick={() => setZoom(ZOOMS[ZOOMS.indexOf(zoom) + 1])}>+</Button>
              </div>
            </DropdownMenuGroup>
            <DropdownMenuItem onClick={() => active && attempt(openExternal(active.url))}><ExternalLink /> {t('openInMyBrowser')}</DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
      {(problem !== null || view?.notice === 'download') && (
        <p role="status" className="flex shrink-0 items-center gap-2 border-b border-border/70 bg-accent/40 px-3 py-1.5 text-xs">
          {problem ? t(problem) : t('downloadsStayOutOfThisBrowser')}
        </p>
      )}
      <div ref={place} className="relative flex min-h-0 flex-1 flex-col overflow-hidden">
        {start ? <Start agent={view?.agent} /> : hidden && still !== null
          ? <img src={still} alt="" className="mx-auto h-full object-contain object-top" style={{ maxWidth: width ?? undefined }} /> : null}
      </div>
      {!start && view !== null && <AgentLine agent={view.agent} />}
    </div>
  )
}

function Tool({ label, pressed, disabled, onClick, children }: {
  label: string; pressed?: boolean; disabled: boolean; onClick: () => void; children: ReactNode
}) {
  return (
    <Tooltip>
      <TooltipTrigger render={<Button variant="ghost" size="icon-sm" aria-label={label} aria-pressed={pressed} disabled={disabled} onClick={onClick}
        className={cn(pressed && 'bg-accent text-accent-foreground')} />}>{children}</TooltipTrigger>
      <TooltipContent>{label}</TooltipContent>
    </Tooltip>
  )
}

function Address({ url, loading, focus, onGo }: { url: string; loading: boolean; focus: boolean; onGo: (typed: string) => void }) {
  const t = useMessages(browserMessages)
  const [typed, setTyped] = useState<string | null>(null)
  const box = useRef<HTMLInputElement>(null)
  useEffect(() => { if (focus) box.current?.focus() }, [focus])
  return (
    <form className="relative mx-1 min-w-0 flex-1" onSubmit={event => {
      event.preventDefault()
      onGo(typed ?? url)
      setTyped(null)
      box.current?.blur()
    }}>
      <input ref={box} aria-label={t('address')} dir="ltr" spellCheck={false} autoCapitalize="off" placeholder={t('searchOrEnterAnAddress')}
        value={typed ?? url} onChange={event => setTyped(event.target.value)}
        onFocus={event => event.target.select()} onBlur={() => setTyped(null)}
        onKeyDown={event => { if (event.key === 'Escape') { event.stopPropagation(); setTyped(null); box.current?.blur() } }}
        className="h-7 w-full rounded-full border border-input bg-input-background px-3 text-xs outline-none placeholder:text-faint-foreground focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50" />
      {loading && <span aria-hidden className="absolute inset-x-3 bottom-0 h-px animate-pulse bg-accent-line motion-reduce:animate-none" />}
    </form>
  )
}

function Tabs({ view, starting, onShow, onClose, onNew }: {
  view: BrowserView; starting: boolean; onShow: (id: number) => void; onClose: (id: number) => void; onNew: () => void
}) {
  const t = useMessages(browserMessages)
  return (
    <div className="flex shrink-0 items-center gap-1 px-2 pt-1.5">
      <div role="tablist" aria-label={t('pages')} className="flex min-w-0 items-center gap-1 overflow-x-auto [scrollbar-width:none]">
        {view.tabs.map(tab => <PageTab key={tab.id} tab={tab} active={!starting && tab.id === view.active} onShow={onShow} onClose={onClose} />)}
      </div>
      <Button variant="ghost" size="icon-xs" aria-label={t('newPage')} aria-pressed={starting} onClick={onNew}><Plus /></Button>
    </div>
  )
}

function PageTab({ tab, active, onShow, onClose }: { tab: BrowserTab; active: boolean; onShow: (id: number) => void; onClose: (id: number) => void }) {
  const t = useMessages(browserMessages)
  const name = tab.title || shortAddress(tab.url)
  return (
    <div role="presentation" className={cn('group/page flex w-40 min-w-24 shrink items-center rounded-md text-muted-foreground hover:text-foreground', active && 'bg-muted text-foreground')}>
      <button type="button" role="tab" aria-selected={active} title={tab.url} onClick={() => onShow(tab.id)}
        className="flex min-w-0 flex-1 items-center gap-1.5 rounded-md py-1 ps-2 text-xs outline-none focus-visible:ring-3 focus-visible:ring-ring/50">
        <Globe aria-hidden className={cn('size-3 shrink-0', tab.loading && 'animate-pulse text-accent-line motion-reduce:animate-none')} />
        <span dir="auto" className="truncate">{name}</span>
      </button>
      <button type="button" aria-label={t('closeName', { name })} onClick={() => onClose(tab.id)}
        className="mx-0.5 grid size-4 shrink-0 place-items-center rounded opacity-0 outline-none group-hover/page:opacity-70 hover:bg-background/60 focus-visible:opacity-100 focus-visible:ring-2 focus-visible:ring-ring/50">
        <X className="size-2.5" aria-hidden />
      </button>
    </div>
  )
}

function Start({ agent }: { agent?: BrowserView['agent'] }) {
  const t = useMessages(browserMessages)
  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-4 p-6 text-center">
      <span className="grid size-12 place-items-center rounded-2xl bg-accent text-accent-foreground"><Globe className="size-5" aria-hidden /></span>
      <div className="max-w-xs space-y-1">
        <h3 className="text-sm font-medium">{t('openAPageBesideTheConversation')}</h3>
        <p className="text-xs text-muted-foreground">{t('typeYourRunningAppSAddress')}</p>
      </div>
      <p className="max-w-xs text-xs text-faint-foreground">{agent === 'own' ? t(AGENT_OWN) : t('anAgentWithThePlaywrightAdd')}</p>
    </div>
  )
}

const AGENT_OWN = 'onThisSystemTheAgentUses'
const AGENT: Record<BrowserView['agent'], keyof typeof browserMessages.en> = {
  shared: 'agentsWithThePlaywrightAddOn',
  off: 'connectingAgentsToThesePages',
  own: AGENT_OWN,
}
function AgentLine({ agent }: { agent: BrowserView['agent'] }) {
  const t = useMessages(browserMessages)
  return (
    <p className="flex shrink-0 items-center gap-1.5 border-t border-border/70 px-3 py-1 text-[0.7rem] text-faint-foreground">
      <Bot className="size-3" aria-hidden /> {t(AGENT[agent])}
    </p>
  )
}
