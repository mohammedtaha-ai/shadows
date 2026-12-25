// One job: going anywhere by name: a page, a conversation, a plan, a project, a setting, a panel.
import { useQueries, useQuery } from '@tanstack/react-query'
import { useNavigate, useParams } from '@tanstack/react-router'
import { Command } from 'cmdk'
import {
  Bot, Boxes, Clock, FolderGit2, Keyboard, LayoutDashboard, Library, ToyBrick, type LucideIcon, MessageSquare, MessageSquarePlus, Orbit,
  PanelLeft, Plus, Search, Settings, Square, SquareTerminal, StepForward, Sun, Workflow,
} from 'lucide-react'
import { useState, type ComponentProps, type ReactNode } from 'react'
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
import { usePalette } from './palette-context'
import { Ltr, useMessages } from '@/i18n'
import { paletteMessages } from './messages'

/** `startProject` is the project a page without one works on, so its own places are offered there too. */
export function CommandPalette({ startProject }: { startProject: string | undefined }) {
  const t = useMessages(paletteMessages)
  const { open, setOpen } = usePalette()
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogContent showCloseButton={false} className="top-[12dvh] flex max-h-[min(30rem,76dvh)] translate-y-0 flex-col gap-0 overflow-hidden p-0 sm:max-w-xl">
        <DialogTitle className="sr-only">{t('title')}</DialogTitle>
        {open && <Palette startProject={startProject} onDone={() => setOpen(false)} />}
      </DialogContent>
    </Dialog>
  )
}

function Palette({ startProject, onDone }: { startProject: string | undefined; onDone: () => void }) {
  const t = useMessages(paletteMessages)
  const named = useMessages(projectMessages)
  const panelName = useMessages(panelsMessages)
  const labels = useSectionLabels()
  const [text, setText] = useState('')
  const navigate = useNavigate()
  const { projectId = startProject } = useParams({ strict: false })
  const projects = useQuery(projectsQuery).data?.filter(project => !project.assistant) ?? []
  const current = projects.find(project => project.id === projectId)
  // The open project's own things come first; the others' are one search away.
  const ordered = current === undefined ? projects : [current, ...projects.filter(project => project !== current)]
  const threads = useQueries({ queries: ordered.map(project => threadsQuery(project.id)) })
  const plans = useQueries({ queries: ordered.map(project => plansQuery(project.id)) })
  const agents = useQuery(agentsQuery).data?.agents.filter(agent => !agent.deleted) ?? []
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

  return (
    <Command label={t('title')} loop className="flex min-h-0 flex-1 flex-col"
      // Every word must be in the entry somewhere, so Arabic and part-words match as typed and nothing far-fetched does.
      filter={(value, search, keywords) => {
        const all = folded(`${value} ${keywords?.join(' ') ?? ''}`)
        const words = folded(search).split(/\s+/).filter(Boolean)
        return words.every(word => all.includes(word)) ? all.startsWith(words[0] ?? '') ? 1 : 0.5 : 0
      }}>
      <div className="flex items-center gap-2.5 border-b border-border px-4">
        <Search aria-hidden className="size-4 shrink-0 text-faint-foreground" />
        <Command.Input value={text} onValueChange={setText} autoFocus dir="auto" placeholder={t('placeholder')}
          className="h-12 w-full bg-transparent text-sm outline-none placeholder:text-faint-foreground" />
        <kbd className="rounded border border-border px-1.5 py-0.5 text-2xs text-faint-foreground max-sm:hidden">Esc</kbd>
      </div>
      <Command.List className="min-h-0 flex-1 overflow-y-auto p-1.5">
        <Command.Empty className="px-3 py-8 text-center text-sm text-muted-foreground">{t('nothing')}</Command.Empty>
        {current !== undefined && <Group heading={current.name}>
          <Item id="new conversation" icon={MessageSquarePlus} onSelect={run(() => navigate({ to: '/projects/$projectId/new', params: { projectId: current.id } }))}>{t('newConversation')}</Item>
          <Item id="overview" icon={LayoutDashboard} onSelect={run(() => navigate({ to: '/projects/$projectId', params: { projectId: current.id } }))}>{t('overview')}</Item>
          <Item id="galaxy" icon={Orbit} onSelect={run(() => navigate({ to: '/projects/$projectId/galaxy', params: { projectId: current.id } }))}>{t('galaxy')}</Item>
          <Item id="waiting for you" icon={Clock} onSelect={run(() => navigate({ to: '/projects/$projectId/waiting', params: { projectId: current.id } }))}>{t('waiting')}</Item>
          <Item id="project settings" icon={Settings} onSelect={run(() => navigate({ to: '/projects/$projectId/settings', params: { projectId: current.id } }))}>{t('projectSettings')}</Item>
          <Item id="environment variables secrets commands" icon={SquareTerminal} onSelect={run(() => navigate({ to: '/projects/$projectId/settings', params: { projectId: current.id }, search: { section: 'environment' } }))}>{t('environment')}</Item>
        </Group>}
        {scoped.length > 0 && <Group heading={t('conversations')}>
          {ordered.map((project, index) => scoped.includes(project) && threads[index]?.data?.slice(0, searching ? undefined : 5).map(thread => (
            <Item key={thread.id} id={`${thread.title} ${thread.id}`} icon={MessageSquare} note={project === current ? undefined : project.name}
              onSelect={run(() => navigate({ to: '/projects/$projectId/threads/$threadId', params: { projectId: project.id, threadId: thread.id } }))}>{thread.title}</Item>
          )))}
        </Group>}
        {scoped.length > 0 && <Group heading={t('plans')}>
          {ordered.map((project, index) => scoped.includes(project) && plans[index]?.data?.map(plan => (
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
          {searching && agents.map(agent => <Item key={agent.slug} id={`${agent.name} ${agent.slug}`} keywords={['agent']} icon={Bot} note={t('agent')}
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
      </Command.List>
    </Command>
  )
}

const NOTHING: ComponentProps<typeof StandingMark>['of'] = { waiting: [], stopped: [], working: [], unread: [] }
/** No project could be read, and a bare name would say that nothing goes on in it. */
const UNREADABLE: typeof NOTHING = { ...NOTHING, unread: [{ part: 'turns', projects: [] }] }

/** Text as it is searched: Arabic is typed without its vowel marks, and its hamzas and endings vary by hand. */
function folded(text: string): string {
  return text.toLowerCase().replace(/[\u064B-\u0652\u0670\u0640]/g, '').replace(/[أإآٱ]/g, 'ا').replace(/ى/g, 'ي').replace(/ة/g, 'ه')
}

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
      <span dir="auto" className="min-w-0 flex-1 truncate text-start">{children}</span>
      {mark !== undefined && <span className="max-w-[60%] shrink-0 truncate">{mark}</span>}
      {note !== undefined && <bdi className="max-w-40 shrink-0 truncate text-xs text-faint-foreground">{note}</bdi>}
      {keys !== undefined && <span className="shrink-0 text-xs text-faint-foreground"><Ltr>{keys}</Ltr></span>}
    </Command.Item>
  )
}
