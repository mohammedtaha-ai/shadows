// One job: the sidebar's main destinations, in the order a person reaches for them.

import { cn } from 'cn'
import { Link, useLocation, useParams } from '@tanstack/react-router'
import {
  Activity, Archive, Blocks, Bot, Clock, Ellipsis, Handshake, LayoutDashboard, LibraryBig, Map, Orbit, PencilRuler, Plug, Plus,
  Route, Search, Settings, Sun, X,
} from 'lucide-react'
import { useRef, useState } from 'react'
import type { Project } from '@/api/projects'
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuGroup, DropdownMenuItem, DropdownMenuLabel, DropdownMenuLinkItem,
  DropdownMenuSeparator, DropdownMenuSub, DropdownMenuSubTrigger, DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { useOpenPalette } from '@/app/command-palette'
import { DayMark, proposalsOf, StandingMark, useStanding } from '@/app/home'
import { useOpenSettings } from '@/app/navigation'
import { useOpenNewProject } from '@/app/new-project'
import { projectMessages } from '@/app/project/messages'
import { PAGE_GROUPS } from '@/app/project/pages'
import { Ltr, useMessages } from '@/i18n'
import { useCurrentProject } from './current-project'
import { sidebarMessages } from './messages'
import { listRow, navRow } from './row-style'
import type { Workspace } from './workspace'

export function NavRows({ workspace, filter, onFilter, onExtensions }: {
  workspace: Workspace
  filter: string
  onFilter: (text: string) => void
  /** The narrow pane closes over a page it may already be on. */
  onExtensions: () => void
}) {
  const t = useMessages(sidebarMessages)
  const path = useLocation().pathname
  const { projectId } = useParams({ strict: false })
  const project = useCurrentProject()
  const openNewProject = useOpenNewProject()
  const openSettings = useOpenSettings()
  const standing = useStanding()
  const row = (active: boolean) => ({ className: navRow(active), 'aria-current': active ? 'page' as const : undefined })
  const drafting = path === '/' || path === '/aylul' || path.endsWith('/new')
  const inside = projectId !== undefined && workspace === 'shadows'
  return (
    <ul className="space-y-0.5">
      <li>
        {workspace === 'aylul'
          ? <Link to="/aylul" {...row(drafting)}><Plus aria-hidden className="size-4.5" />{t('new')}</Link>
          : inside
            ? <Link to="/projects/$projectId/new" params={{ projectId }} {...row(drafting)}><Plus aria-hidden className="size-4.5" />{t('new')}</Link>
            : <Link to="/" {...row(drafting)}><Plus aria-hidden className="size-4.5" />{t('new')}</Link>}
      </li>
      <li><SearchRow workspace={workspace} filter={filter} onFilter={onFilter} /></li>
      <li>
        <Link to="/today" {...row(path === '/today')}>
          <Sun aria-hidden className="size-4.5" />{t('today')}
          <DayMark standing={standing} className="ms-auto" />
        </Link>
      </li>
      {workspace === 'aylul' ? (
        <li>
          <button type="button" className={navRow(false)} onClick={() => openSettings('agents', 'new')}>
            <Bot aria-hidden className="size-4.5" />{t('newAgent')}
          </button>
        </li>
      ) : (
        <>
          <li className="relative flex items-center">
            <Link to="/projects" {...row(path === '/projects')}><Archive aria-hidden className="size-4.5" />{t('projects')}</Link>
            <button
              type="button"
              aria-label={t('newProject')}
              title={t('newProject')}
              onClick={openNewProject}
              className="absolute end-1.5 rounded-md p-1 text-muted-foreground outline-none hover:bg-foreground/8 hover:text-sidebar-foreground focus-visible:ring-2 focus-visible:ring-ring/60"
            >
              <Plus aria-hidden className="size-4" />
            </button>
          </li>
          {project !== undefined && (
            <li>
              <Link to="/projects/$projectId/workspace" params={{ projectId: project.id }} {...row(path.endsWith('/workspace'))}>
                <LibraryBig aria-hidden className="size-4.5" />{t('library')}
              </Link>
            </li>
          )}
        </>
      )}
      <li>
        <Link
          to="/extensions"
          search={prev => ({ settings: prev.settings, agent: prev.agent, project: projectId })}
          onClick={onExtensions}
          {...row(path.startsWith('/extensions'))}
        >
          <Plug aria-hidden className="size-4.5" />{t('extensions')}
        </Link>
      </li>
      <li><MoreMenu project={workspace === 'shadows' ? project : undefined} /></li>
    </ul>
  )
}

/** The Search row turns into the field it opens, in place. The lists under it hold names only; its words can be taken on
 * to the search over everything, by the row under the field or by Enter. */
function SearchRow({ workspace, filter, onFilter }: { workspace: Workspace; filter: string; onFilter: (text: string) => void }) {
  const t = useMessages(sidebarMessages)
  const [open, setOpen] = useState(false)
  const searchAll = useOpenPalette()
  const words = filter.trim()
  const input = useRef<HTMLInputElement | null>(null)
  const row = useRef<HTMLButtonElement | null>(null)
  const close = () => {
    setOpen(false)
    onFilter('')
    requestAnimationFrame(() => row.current?.focus())
  }
  if (!open) {
    return (
      <button
        ref={row}
        type="button"
        aria-label={t('searchSidebar')}
        className={navRow(false)}
        onClick={() => { setOpen(true); requestAnimationFrame(() => input.current?.focus()) }}
      >
        <Search aria-hidden className="size-4.5" />{t('search')}
      </button>
    )
  }
  return (<>
    <div className={cn(navRow(false), 'relative bg-foreground/6 focus-within:ring-2 focus-within:ring-ring/60')}>
      <Search aria-hidden className="size-4.5" />
      <input
        ref={input}
        type="search"
        dir={filter === '' ? undefined : 'auto'}
        value={filter}
        onChange={(e) => onFilter(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Escape') { e.stopPropagation(); close() }
          // While Arabic or another script is being composed, Enter belongs to the keyboard.
          if (e.key === 'Enter' && words !== '' && !e.nativeEvent.isComposing) { e.preventDefault(); searchAll(words) }
        }}
        placeholder={workspace === 'aylul' ? t('filterAgents') : t('filterProjects')}
        aria-label={t('filterSidebar')}
        className="min-w-0 flex-1 bg-transparent text-sm outline-none placeholder:text-faint-foreground [&::-webkit-search-cancel-button]:hidden"
      />
      <button
        type="button"
        aria-label={filter === '' ? t('closeSearch') : t('clearFilter')}
        onClick={() => { if (filter === '') close(); else { onFilter(''); input.current?.focus() } }}
        className="rounded-md p-0.5 text-muted-foreground outline-none hover:text-sidebar-foreground focus-visible:ring-2 focus-visible:ring-ring/60"
      >
        <X aria-hidden className="size-3.5" />
      </button>
    </div>
    {words !== '' && <button type="button" className={cn(listRow(false), 'mt-0.5 text-muted-foreground')} onClick={() => searchAll(words)}>
      <span className="truncate">{t('searchEverythingFor', { words })}</span>
      <span aria-hidden className="ms-auto text-xs text-faint-foreground">↵</span>
    </button>}
  </>)
}

/** What has no row of its own: the search over everything, and the current project's other pages. */
function MoreMenu({ project }: { project: Project | undefined }) {
  const t = useMessages(sidebarMessages)
  const openPalette = useOpenPalette()
  return (
    <DropdownMenu>
      <DropdownMenuTrigger className={cn(navRow(false), 'data-popup-open:bg-foreground/6')}>
        <Ellipsis aria-hidden className="size-4.5" />{t('more')}
      </DropdownMenuTrigger>
      <DropdownMenuContent side="inline-end" className="min-w-52">
        <DropdownMenuItem onClick={() => openPalette()}>
          <Search aria-hidden />{t('searchEverything')}
          <span className="ms-auto text-xs text-muted-foreground"><Ltr>Ctrl+K</Ltr></span>
        </DropdownMenuItem>
        {project !== undefined && <><DropdownMenuSeparator /><ProjectPages project={project} /></>}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

const GROUP_ICONS = { design: PencilRuler, plan: Route } as const

function ProjectPages({ project }: { project: Project }) {
  const t = useMessages(sidebarMessages)
  const page = useMessages(projectMessages)
  const { day } = useStanding(project.id)
  const params = { projectId: project.id }
  return (
    <DropdownMenuGroup>
      <DropdownMenuLabel><bdi>{project.name}</bdi></DropdownMenuLabel>
      <DropdownMenuLinkItem render={<Link to="/projects/$projectId" params={params} />}>
        <LayoutDashboard aria-hidden />{t('overview')}
      </DropdownMenuLinkItem>
      <DropdownMenuLinkItem render={<Link to="/projects/$projectId/galaxy" params={params} />}>
        <Orbit aria-hidden />{t('galaxy')}
      </DropdownMenuLinkItem>
      <DropdownMenuLinkItem render={<Link to="/projects/$projectId/waiting" params={params} />}>
        <Clock aria-hidden />{t('proposals')}
        {day !== undefined && <StandingMark of={proposalsOf(day)} className="ms-auto" />}
      </DropdownMenuLinkItem>
      {PAGE_GROUPS.map(group => {
        const Icon = GROUP_ICONS[group.id]
        return (
          <DropdownMenuSub key={group.id}>
            <DropdownMenuSubTrigger><Icon aria-hidden />{page(group.label)}</DropdownMenuSubTrigger>
            <DropdownMenuContent side="inline-end" alignOffset={-6}>
              {group.pages.map(entry => (
                <DropdownMenuLinkItem key={entry.id} render={<Link to={entry.address.to} params={params} search={entry.address.search as never} />}>
                  <entry.icon aria-hidden />{page(entry.label)}
                </DropdownMenuLinkItem>
              ))}
            </DropdownMenuContent>
          </DropdownMenuSub>
        )
      })}
      <DropdownMenuLinkItem render={<Link to="/projects/$projectId/map" params={params} />}>
        <Map aria-hidden />{t('map')}
      </DropdownMenuLinkItem>
      <DropdownMenuLinkItem render={<Link to="/projects/$projectId/agreements" params={params} />}>
        <Handshake aria-hidden />{t('agreements')}
      </DropdownMenuLinkItem>
      <DropdownMenuLinkItem render={<Link to="/projects/$projectId/state" params={params} />}>
        <Activity aria-hidden />{t('projectState')}
      </DropdownMenuLinkItem>
      <DropdownMenuLinkItem render={<Link to="/projects/$projectId/settings" params={params} search={{ section: 'environment' }} />}>
        <Blocks aria-hidden />{t('environment')}
      </DropdownMenuLinkItem>
      <DropdownMenuLinkItem render={<Link to="/projects/$projectId/settings" params={params} />}>
        <Settings aria-hidden />{t('projectSettings')}
      </DropdownMenuLinkItem>
    </DropdownMenuGroup>
  )
}
