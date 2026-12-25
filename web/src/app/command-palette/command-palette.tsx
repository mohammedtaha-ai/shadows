// One job: going anywhere by some words: a page, a conversation, a plan, a setting, or a thing of the open project.
import { useQueries, useQuery } from '@tanstack/react-query'
import { useNavigate, useParams } from '@tanstack/react-router'
import { Command } from 'cmdk'
import {
  Bot, Boxes, Clock, FolderGit2, Keyboard, LayoutDashboard, Library, ToyBrick, type LucideIcon, MessageSquare, MessageSquarePlus, Orbit,
  PanelLeft, Plus, Search, Settings, Square, SquareTerminal, StepForward, Sun, Workflow,
} from 'lucide-react'
import { Fragment, useState, type ComponentProps, type ReactNode } from 'react'
import { agentsQuery } from '@/api/aylul-profiles'
import { projectsQuery } from '@/api/projects'
import { threadsQuery } from '@/api/threads'
import { plansQuery } from '@/api/workflows'
import { dayOf, StandingMark, useStanding } from '@/app/home'
import { useOpenNewProject } from '@/app/new-project'
import { useOpenSettings } from '@/app/navigation'
import { usePanels } from '@/app/panels'
import { panelsMessages } from '@/app/panels/messages'
import { projectMessages } from '@/app/project/messages'
import { PAGE_GROUPS } from '@/app/project/pages'
import { useSectionLabels, visibleSections } from '@/app/settings'
import { KEYS, shortcutMessages, useShortcutActions } from '@/app/shortcuts'
import { stopAllMessages, useStopAll } from '@/app/stop-all'
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import { ReadLine } from '../read-line'
import { fit, fitting, wordsOf } from './matching'
import { usePalette } from './palette-context'
import { Ltr, useLocale, useMessages } from '@/i18n'
import { paletteMessages } from './messages'
import { type FoundRow, type Read, type Source, useProjectSources, useSteady } from './use-found'
import { useSaid } from './use-said'

/** `startProject` is the project a page without one works on, so its own places are offered there too. */
export function CommandPalette({ startProject }: { startProject: string | undefined }) {
  const t = useMessages(paletteMessages)
  const { open, first, setOpen } = usePalette()
  return (
    <Dialog open={open} onOpenChange={next => setOpen(next)}>
      <DialogContent showCloseButton={false} className="top-[12dvh] flex max-h-[min(30rem,76dvh)] translate-y-0 flex-col gap-0 overflow-hidden p-0 sm:max-w-xl">
        <DialogTitle className="sr-only">{t('title')}</DialogTitle>
        {open && <Palette first={first} startProject={startProject} onDone={() => setOpen(false)} />}
      </DialogContent>
    </Dialog>
  )
}

function Palette({ first, startProject, onDone }: { first: string; startProject: string | undefined; onDone: () => void }) {
  const t = useMessages(paletteMessages)
  const named = useMessages(projectMessages)
  const panelName = useMessages(panelsMessages)
  const labels = useSectionLabels()
  const { locale } = useLocale()
  const [text, setText] = useState(first)
  const navigate = useNavigate()
  const { projectId = startProject } = useParams({ strict: false })
  const projectsRead = useQuery(projectsQuery)
  const projects = projectsRead.data?.filter(project => !project.assistant) ?? []
  const current = projects.find(project => project.id === projectId)
  // The open project's own things come first; the others' are one search away.
  const ordered = current === undefined ? projects : [current, ...projects.filter(project => project !== current)]
  const threads = useQueries({ queries: ordered.map(project => threadsQuery(project.id)) })
  const plans = useQueries({ queries: ordered.map(project => plansQuery(project.id)) })
  const agentsRead = useQuery(agentsQuery)
  const agents = agentsRead.data?.agents.filter(agent => !agent.deleted) ?? []
  const panels = usePanels()
  const standing = useStanding().read
  const go = useShortcutActions()
  const key = useMessages(shortcutMessages)
  const stopAll = useStopAll()
  const stopping = useMessages(stopAllMessages)
  const openSettings = useOpenSettings()
  const openNewProject = useOpenNewProject()
  const searching = text.trim() !== ''
  const run = (action: () => unknown) => () => { onDone(); void action() }
  const scoped = searching ? ordered : current === undefined ? [] : [current]

  const typed = text.trim()
  /** A list of names that may arrive after the words were typed. */
  const names = (id: string, name: string, read: Read, rows: () => FoundRow[]): Source => ({
    id, name, read, ready: read.data !== undefined, find: () => {
      const { items, more } = fitting(rows(), wordsOf(typed), Infinity, row => row.label, () => '')
      return { rows: items, more }
    },
  })
  const lists = [
    ...ordered.map((project, index) => names(`threads ${project.id}`, t('conversations'), threads[index]!, () => threads[index]!.data!.map(thread => ({
      id: thread.id, icon: MessageSquare, label: thread.title, project: project.name,
      open: () => navigate({ to: '/projects/$projectId/threads/$threadId', params: { projectId: project.id, threadId: thread.id } }),
    })))),
    ...ordered.map((project, index) => names(`plans ${project.id}`, t('plans'), plans[index]!, () => plans[index]!.data!.map(plan => ({
      id: plan.id, icon: Workflow, label: plan.title, project: project.name,
      open: () => navigate({ to: '/projects/$projectId/workflows/$workflowId', params: { projectId: project.id, workflowId: plan.id } }),
    })))),
    names('agents', t('agents'), agentsRead, () => agents.map(agent => ({
      id: agent.slug, icon: Bot, label: agent.name, project: 'AYLUL', open: () => navigate({ to: '/aylul/agents/$slug/new', params: { slug: agent.slug } }),
    }))),
  ]
  const read = () => new Set(lists.filter(list => list.ready).map(list => list.id))
  /** The lists that were here when these words were typed; the others go below what is drawn already. */
  const [here, setHere] = useState(read)
  const own = useProjectSources(current, typed)
  const said = useSaid(typed, { project: id => projects.find(project => project.id === id)?.name ?? '', agent: slug => agents.find(agent => agent.slug === slug)?.name ?? slug })
  const found = useSteady(typed, searching ? [...lists.filter(list => !here.has(list.id)), ...own.sources, ...said.parts] : [])
  const notes = current === undefined ? [t('openForMore')] : own.notes
  const all: { name: string; read: Read; ready?: boolean }[] = [
    { name: t('projects'), read: projectsRead }, ...lists, ...own.sources, ...searching ? [said] : []]
  const unread = all.filter(source => source.read.error !== null)
  const lost = unread.filter(source => source.read.data === undefined)
  const pending = all.filter(source => source.read.error === null && !(source.ready ?? source.read.data !== undefined))
  const together = (sources: { name: string }[]) => new Intl.ListFormat(locale).format([...new Set(sources.map(source => source.name))])

  return (<>
    <Command label={t('title')} loop className="flex min-h-0 flex-1 flex-col"
      // Every word must be in the entry somewhere, so Arabic and part-words match as typed and nothing far-fetched does.
      filter={(value, search, keywords) => keywords?.[0] === FOUND ? 0.1 : fit(wordsOf(search), `${value} ${keywords?.join(' ') ?? ''}`)}>
      <div className="flex items-center gap-2.5 border-b border-border px-4">
        <Search aria-hidden className="size-4 shrink-0 text-faint-foreground" />
        <Command.Input value={text} onValueChange={next => { setText(next); setHere(read()) }} autoFocus dir="auto" placeholder={t('placeholder')}
          className="h-12 w-full bg-transparent text-sm outline-none placeholder:text-faint-foreground" />
        <kbd className="rounded border border-border px-1.5 py-0.5 text-2xs text-faint-foreground max-sm:hidden">Esc</kbd>
      </div>
      <Command.List className="min-h-0 flex-1 overflow-y-auto p-1.5">
        <Command.Empty className="px-3 py-8 text-center text-sm text-muted-foreground">{t(pending.length > 0 ? 'nothingYet' : lost.length > 0 ? 'nothingRead' : 'nothing')}</Command.Empty>
        {current !== undefined && <Group heading={current.name}>
          <Item id="new conversation" icon={MessageSquarePlus} onSelect={run(() => navigate({ to: '/projects/$projectId/new', params: { projectId: current.id } }))}>{t('newConversation')}</Item>
          <Item id="overview" icon={LayoutDashboard} onSelect={run(() => navigate({ to: '/projects/$projectId', params: { projectId: current.id } }))}>{t('overview')}</Item>
          <Item id="galaxy" icon={Orbit} onSelect={run(() => navigate({ to: '/projects/$projectId/galaxy', params: { projectId: current.id } }))}>{t('galaxy')}</Item>
          <Item id="waiting for you" icon={Clock} onSelect={run(() => navigate({ to: '/projects/$projectId/waiting', params: { projectId: current.id } }))}>{t('waiting')}</Item>
          <Item id="project settings" icon={Settings} onSelect={run(() => navigate({ to: '/projects/$projectId/settings', params: { projectId: current.id } }))}>{t('projectSettings')}</Item>
          <Item id="environment variables secrets commands" icon={SquareTerminal} onSelect={run(() => navigate({ to: '/projects/$projectId/settings', params: { projectId: current.id }, search: { section: 'environment' } }))}>{t('environment')}</Item>
        </Group>}
        {scoped.length > 0 && <Group heading={t('conversations')}>
          {ordered.map((project, index) => scoped.includes(project) && (!searching || here.has(`threads ${project.id}`)) && threads[index]?.data?.slice(0, searching ? undefined : 5).map(thread => (
            <Item key={thread.id} id={`${thread.title} ${thread.id}`} icon={MessageSquare} note={project === current ? undefined : project.name}
              onSelect={run(() => navigate({ to: '/projects/$projectId/threads/$threadId', params: { projectId: project.id, threadId: thread.id } }))}>{thread.title}</Item>
          )))}
        </Group>}
        {scoped.length > 0 && <Group heading={t('plans')}>
          {ordered.map((project, index) => scoped.includes(project) && (!searching || here.has(`plans ${project.id}`)) && plans[index]?.data?.map(plan => (
            <Item key={plan.id} id={`${plan.title} ${plan.id}`} icon={Workflow} note={project === current ? undefined : project.name}
              onSelect={run(() => navigate({ to: '/projects/$projectId/workflows/$workflowId', params: { projectId: project.id, workflowId: plan.id } }))}>{plan.title}</Item>
          )))}
        </Group>}
        {current !== undefined && <Group heading={t('pages')}>
          {PAGE_GROUPS.map(group => group.pages.map(page => (
            <Item key={page.id} id={`${page.id} ${group.id} page`} icon={page.icon} note={named(group.label)}
              onSelect={run(() => navigate({ to: page.address.to, params: { projectId: current.id }, search: page.address.search as never }))}>{named(page.label)}</Item>
          )))}
        </Group>}
        <Group heading={t('projects')}>
          {projects.map(project => <Item key={project.id} id={`${project.name} ${project.id}`} keywords={['project', project.directory ?? '']} icon={FolderGit2}
            mark={<StandingMark worded of={standing.data === undefined ? standing.isError ? UNREADABLE : NOTHING : dayOf(standing.data, project.id)} />}
            onSelect={run(() => navigate({ to: '/projects/$projectId', params: { projectId: project.id } }))}>{project.name}</Item>)}
          <Item id="new project" icon={Plus} onSelect={run(openNewProject)}>{t('newProject')}</Item>
        </Group>
        <Group heading={t('goTo')}>
          <Item id="next waiting needs you" icon={StepForward} keys={KEYS.next} onSelect={run(go.next)}>{key('next')}</Item>
          {stopAll !== null && <Item id="stop all running agents" icon={Square} onSelect={run(stopAll)}>{stopping('stopAll')}</Item>}
          <Item id="home new session" icon={MessageSquarePlus} onSelect={run(() => navigate({ to: '/' }))}>{t('newSession')}</Item>
          <Item id="today dashboard" icon={Sun} keys={KEYS.today} onSelect={run(go.today)}>{t('today')}</Item>
          <Item id="all projects" icon={FolderGit2} onSelect={run(() => navigate({ to: '/projects' }))}>{t('allProjects')}</Item>
          <Item id="aylul" icon={Bot} onSelect={run(() => navigate({ to: '/aylul' }))}>AYLUL</Item>
          <Item id="capabilities extensions marketplace" icon={Boxes} onSelect={run(() => navigate({ to: '/extensions' }))}>{t('plugins')}</Item>
          <Item id="add-ons browser computer use registry docs" icon={ToyBrick} onSelect={run(() => navigate({ to: '/extensions/add-ons' }))}>{t('addOns')}</Item>
          <Item id="shadows library plugins skills mcp" icon={Library} onSelect={run(() => navigate({ to: '/extensions/library' }))}>{t('library')}</Item>
          {searching && here.has('agents') && agents.map(agent => <Item key={agent.slug} id={`${agent.name} ${agent.slug}`} keywords={['agent']} icon={Bot} note={t('agent')}
            onSelect={run(() => navigate({ to: '/aylul/agents/$slug/new', params: { slug: agent.slug } }))}>{agent.name}</Item>)}
        </Group>
        {panels.offered.length > 0 && <Group heading={t('openBeside')}>
          {panels.offered.map(panel => <Item key={panel.id} id={`${panel.id} panel`} icon={panel.icon} onSelect={run(() => panels.open(panel.id))}>{panelName(panel.title)}</Item>)}
        </Group>}
        <Group heading={t('settings')}>
          {visibleSections().map(section => <Item key={section.id} id={`${section.id} settings`} keywords={[section.label, section.group, labels.group(section.group), ...section.words ?? []]} icon={Settings}
            onSelect={run(() => openSettings(section.id))}>{labels.section(section)}</Item>)}
          <Item id="hide show sidebar" icon={PanelLeft} keys={KEYS.sidebar} onSelect={run(() => window.dispatchEvent(new KeyboardEvent('keydown', { key: 'b', code: 'KeyB', ctrlKey: true })))}>{t('toggleSidebar')}</Item>
          <Item id="keyboard shortcuts keys help" icon={Keyboard} keys={KEYS.list} onSelect={run(go.list)}>{key('title')}</Item>
        </Group>
        {found.map(group => <Group key={group.id} heading={group.more ? t('firstOf', { name: group.name, n: group.rows.length }) : group.name}>
          {group.rows.map(row => <FoundItem key={row.id} id={`${group.id} ${row.id}`} row={row} onSelect={run(row.open)} />)}
        </Group>)}
      </Command.List>
    </Command>
    {(searching || unread.length > 0) && <div className="space-y-1 border-t border-border px-4 py-2 text-xs text-muted-foreground">
      {/* One line for both, so that a source that answers does not change the height at every letter. */}
      {searching && <p>{pending.length > 0 ? t('stillSearching', { names: together(pending) }) : notes[0]}</p>}
      {searching && notes.slice(1).map(note => <p key={note}>{note}</p>)}
      <ReadLine read={unread.map(source => source.read)} unread={t('notSearched', { names: together(lost) })} narrow />
    </div>}
  </>)
}

const NOTHING: ComponentProps<typeof StandingMark>['of'] = { waiting: [], stopped: [], working: [], unread: [] }
/** No project could be read, and a bare name would say that nothing goes on in it. */
const UNREADABLE: typeof NOTHING = { ...NOTHING, unread: [{ part: 'turns', projects: [] }] }

/** Marks a row that was matched before it was drawn: it stays, after every row of the palette's own. */
const FOUND = 'found by a source of its own'

function Group({ heading, children }: { heading: string; children: ReactNode }) {
  return <Command.Group heading={<bdi>{heading}</bdi>} className="[&_[cmdk-group-heading]]:px-2.5 [&_[cmdk-group-heading]]:pt-2.5 [&_[cmdk-group-heading]]:pb-1 [&_[cmdk-group-heading]]:text-2xs [&_[cmdk-group-heading]]:font-medium [&_[cmdk-group-heading]]:text-faint-foreground">{children}</Command.Group>
}

function Item({ id, keywords, icon: Icon, note, keys, mark, onSelect, children }: {
  id: string; keywords?: string[]; icon: LucideIcon; note?: string; keys?: string; mark?: ReactNode; onSelect: () => void; children: string
}) {
  return (
    <Command.Item value={id} keywords={[children, ...keywords ?? []]} onSelect={onSelect}
      className="flex cursor-default items-center gap-2.5 rounded-lg px-2.5 py-2 text-sm data-[selected=true]:bg-accent data-[selected=true]:text-accent-foreground">
      <Icon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
      {/* As wide as its words, so a name in the other language stays beside its icon. */}
      <span className="min-w-0 flex-1"><span dir="auto" className="block w-fit max-w-full truncate">{children}</span></span>
      {mark !== undefined && <span className="max-w-[60%] shrink-0 truncate">{mark}</span>}
      {note !== undefined && <bdi className="max-w-40 shrink-0 truncate text-xs text-faint-foreground">{note}</bdi>}
      {keys !== undefined && <span className="shrink-0 text-xs text-faint-foreground"><Ltr>{keys}</Ltr></span>}
    </Command.Item>
  )
}

/** A row of the open project's own things, with where it stands under it and the project beside it. */
function FoundItem({ id, row: { icon: Icon, label, marks, under, code, project }, onSelect }: { id: string; row: FoundRow; onSelect: () => void }) {
  return (
    <Command.Item value={id} keywords={[FOUND]} onSelect={onSelect}
      className="flex cursor-default items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-sm data-[selected=true]:bg-accent data-[selected=true]:text-accent-foreground">
      <Icon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
      <span className="flex min-w-0 flex-1 flex-col items-start">
        {marks === undefined ? <span dir={code === undefined ? 'auto' : 'ltr'} className="max-w-full truncate">{label}</span>
          : <span dir="auto" className="line-clamp-2 max-w-full text-start break-words">{marked(label, marks)}</span>}
        {typeof under === 'string' ? under !== '' && <span dir={code === undefined ? 'auto' : 'ltr'} className="max-w-full truncate text-xs text-muted-foreground">{under}</span>
          : under !== undefined && <span className="max-w-full truncate text-xs text-muted-foreground">{under.map((part, index) => <Fragment key={index}>{index > 0 && ' · '}<bdi>{part}</bdi></Fragment>)}</span>}
      </span>
      <bdi className="max-w-[35%] shrink-0 truncate text-xs text-faint-foreground">{project}</bdi>
    </Command.Item>
  )
}

/** A stretch of a message with the words that were searched for in bold. */
function marked(text: string, marks: NonNullable<FoundRow['marks']>): ReactNode[] {
  const parts: ReactNode[] = []
  let from = 0
  for (const { start, length } of marks) {
    parts.push(text.slice(from, start), <mark key={start} className="bg-transparent font-semibold text-inherit">{text.slice(start, start + length)}</mark>)
    from = start + length
  }
  return [...parts, text.slice(from)]
}
