// One job: the thin bar of the app's parts, always in reach, with the daemon and Settings at its foot.
import { tr } from '@/i18n'
import { cn } from 'cn'
import { useQuery } from '@tanstack/react-query'
import { useParams, useSearch } from '@tanstack/react-router'
import { Bot, Boxes, FolderGit2, House, type LucideIcon, Search, Settings } from 'lucide-react'
import type { ReactElement } from 'react'
import { groupsQuery } from '@/api/groups'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { ActivityMark } from '@/app/activity-mark'
import { useOpenPalette } from '@/app/command-palette'
import { ConnectionIndicator } from '@/app/daemon-status'
import { DesktopRailActions } from '@/app/desktop'
import { useOpenSettings } from '@/app/navigation'
import { useWaitingTotal } from '@/app/home/feed'
import { type Area, useOpenArea } from './area'

const AREAS: { id: Area; label: string; icon: LucideIcon }[] = [
  { id: 'home', label: tr('shell.home'), icon: House },
  { id: 'projects', label: tr('shell.projects'), icon: FolderGit2 },
  { id: 'aylul', label: tr('shell.aylul'), icon: Bot },
  { id: 'capabilities', label: tr('shell.capabilities'), icon: Boxes },
]

const item = (active: boolean) => cn(
  'relative grid size-10 place-items-center rounded-xl outline-none transition-colors focus-visible:ring-3 focus-visible:ring-ring/50',
  active ? 'bg-sidebar-selected text-accent-foreground' : 'text-muted-foreground hover:bg-sidebar-accent hover:text-sidebar-foreground',
)

export function Rail({ area }: { area: Area }) {
  const { projectId } = useParams({ strict: false })
  const areas = useOpenArea(area)
  const openSettings = useOpenSettings()
  const openPalette = useOpenPalette()
  const onSettings = useSearch({ from: '__root__' }).settings !== undefined
  const waiting = useWaitingTotal()
  // The list is read by the AYLUL pages; here it only lights the dot, so it is not asked for.
  const needsYou = useQuery({ ...groupsQuery, enabled: false }).data?.some(group => group.needs_you) === true
  return (
    <nav aria-label={tr('shell.main')} className="flex w-14 shrink-0 flex-col items-center gap-1 border-e border-sidebar-border/70 bg-rail py-2.5">
      <span className="mb-1.5 grid size-10 place-items-center" title="Shadows"><ActivityMark state="idle" size={24} /></span>
      <Labelled label={tr('shell.searchCtrlK')}>
        <button type="button" aria-label={tr('shell.search')} onClick={openPalette} className={item(false)}><Search aria-hidden className="size-[1.15rem]" /></button>
      </Labelled>
      {AREAS.map(({ id, label, icon: Icon }) => (
        <Labelled key={id} label={label}>
          <a href={areas.href(id)} aria-label={label} aria-current={area === id ? 'true' : undefined} className={item(area === id)}
            onClick={event => {
              if (event.metaKey || event.ctrlKey || event.shiftKey || event.button !== 0) return
              event.preventDefault()
              areas.open(id)
            }}>
            {area === id && <span aria-hidden className="absolute inset-y-2.5 -start-2 w-[3px] rounded-full bg-accent-line" />}
            <Icon aria-hidden className="size-[1.15rem]" />
            {id === 'home' && waiting > 0 && <Count value={waiting} />}
            {id === 'aylul' && needsYou && <span role="img" aria-label={tr('shell.needsYou')} className="absolute end-1.5 top-1.5 size-2 rounded-full bg-warning" />}
          </a>
        </Labelled>
      ))}
      <div className="mt-auto flex flex-col items-center gap-1">
        <DesktopRailActions className={item(false)} />
        <ConnectionIndicator projectId={projectId} />
        <Labelled label={tr('shell.settings')}>
          <button type="button" data-settings-trigger aria-label={tr('shell.settings')} aria-current={onSettings ? 'page' : undefined}
            onClick={() => openSettings('general')} className={item(onSettings)}>
            <Settings aria-hidden className="size-[1.15rem]" />
          </button>
        </Labelled>
      </div>
    </nav>
  )
}

function Labelled({ label, children }: { label: string; children: ReactElement }) {
  return <Tooltip>
    <TooltipTrigger delay={250} render={children} />
    <TooltipContent side="inline-end">{label}</TooltipContent>
  </Tooltip>
}

function Count({ value }: { value: number }) {
  return <span aria-label={tr('shell.waitingForYou', { value })}
    className="absolute -end-0.5 top-0.5 min-w-4 rounded-full bg-warning px-1 text-center text-[10px] leading-4 font-semibold text-background tabular-nums">
    {value > 9 ? '9+' : value}
  </span>
}
