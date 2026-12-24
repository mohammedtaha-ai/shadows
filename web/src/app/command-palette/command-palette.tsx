// One job: going anywhere by name: a page, a conversation, a plan, a project, a setting, a panel.
import { useQueries, useQuery } from '@tanstack/react-query'
import { useNavigate, useParams, useRouter } from '@tanstack/react-router'
import { Command } from 'cmdk'
import {
  Bot, Boxes, Clock, FolderGit2, House, LayoutDashboard, Library, ToyBrick, type LucideIcon, MessageSquare, MessageSquarePlus, Orbit,
  PanelLeft, Plus, Search, Settings, Workflow,
} from 'lucide-react'
import { useState, type ReactNode } from 'react'
import { agentsQuery } from '@/api/aylul-profiles'
import { projectsQuery } from '@/api/projects'
import { threadsQuery } from '@/api/threads'
import { plansQuery } from '@/api/workflows'
import { useOpenNewProject } from '@/app/new-project'
import { useOpenSettings } from '@/app/navigation'
import { usePanels } from '@/app/panels'
import { PAGE_GROUPS } from '@/app/project/pages'
import { visibleSections } from '@/app/settings/sections'
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import { usePalette } from './palette-context'

export function CommandPalette() {
  const { open, setOpen } = usePalette()
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogContent showCloseButton={false} className="top-[12dvh] flex max-h-[min(30rem,76dvh)] translate-y-0 flex-col gap-0 overflow-hidden p-0 sm:max-w-xl">
        <DialogTitle className="sr-only">Go to anything</DialogTitle>
        {open && <Palette onDone={() => setOpen(false)} />}
      </DialogContent>
    </Dialog>
  )
}

function Palette({ onDone }: { onDone: () => void }) {
  const [text, setText] = useState('')
  const navigate = useNavigate()
  const router = useRouter()
  const { projectId: open } = useParams({ strict: false })
  const projects = useQuery(projectsQuery).data?.filter(project => !project.assistant) ?? []
  const current = projects.find(project => project.id === open)
  // The open project's own things come first; the others' are one search away.
  const ordered = current === undefined ? projects : [current, ...projects.filter(project => project !== current)]
  const threads = useQueries({ queries: ordered.map(project => threadsQuery(project.id)) })
  const plans = useQueries({ queries: ordered.map(project => plansQuery(project.id)) })
  const agents = useQuery(agentsQuery).data?.agents.filter(agent => !agent.deleted) ?? []
  const panels = usePanels()
  const openSettings = useOpenSettings()
  const openNewProject = useOpenNewProject()
  const searching = text.trim() !== ''
  const run = (action: () => unknown) => () => { onDone(); void action() }
  const scoped = searching ? ordered : current === undefined ? [] : [current]

  return (
    <Command label="Go to anything" loop className="flex min-h-0 flex-1 flex-col"
      // Every word must be in the entry somewhere, so Arabic and part-words match as typed and nothing far-fetched does.
      filter={(value, search, keywords) => {
        const all = `${value} ${keywords?.join(' ') ?? ''}`.toLowerCase()
        const words = search.toLowerCase().split(/\s+/).filter(Boolean)
        return words.every(word => all.includes(word)) ? all.startsWith(words[0] ?? '') ? 1 : 0.5 : 0
      }}>
      <div className="flex items-center gap-2.5 border-b border-border px-4">
        <Search aria-hidden className="size-4 shrink-0 text-faint-foreground" />
        <Command.Input value={text} onValueChange={setText} autoFocus dir="auto" placeholder="Go to a page, conversation, plan or setting"
          className="h-12 w-full bg-transparent text-sm outline-none placeholder:text-faint-foreground" />
        <kbd className="rounded border border-border px-1.5 py-0.5 text-2xs text-faint-foreground max-sm:hidden">Esc</kbd>
      </div>
      <Command.List className="min-h-0 flex-1 overflow-y-auto p-1.5">
        <Command.Empty className="px-3 py-8 text-center text-sm text-muted-foreground">Nothing by that name.</Command.Empty>
        {current !== undefined && <Group heading={current.name}>
          <Item id="new conversation" icon={MessageSquarePlus} onSelect={run(() => navigate({ to: '/projects/$projectId/new', params: { projectId: current.id } }))}>New conversation</Item>
          <Item id="overview" icon={LayoutDashboard} onSelect={run(() => navigate({ to: '/projects/$projectId', params: { projectId: current.id } }))}>Overview</Item>
          {Object.hasOwn(router.routesByPath, '/projects/$projectId/galaxy') &&
            <Item id="galaxy" icon={Orbit} onSelect={run(() => router.history.push(`/projects/${current.id}/galaxy`))}>Galaxy</Item>}
          <Item id="waiting for you" icon={Clock} onSelect={run(() => navigate({ to: '/projects/$projectId/waiting', params: { projectId: current.id } }))}>Waiting for you</Item>
          <Item id="project settings" icon={Settings} onSelect={run(() => navigate({ to: '/projects/$projectId/settings', params: { projectId: current.id } }))}>Project settings</Item>
        </Group>}
        {scoped.length > 0 && <Group heading="Conversations">
          {ordered.map((project, index) => scoped.includes(project) && threads[index]?.data?.slice(0, searching ? undefined : 5).map(thread => (
            <Item key={thread.id} id={`${thread.title} ${thread.id}`} icon={MessageSquare} note={project === current ? undefined : project.name}
              onSelect={run(() => navigate({ to: '/projects/$projectId/threads/$threadId', params: { projectId: project.id, threadId: thread.id } }))}>{thread.title}</Item>
          )))}
        </Group>}
        {scoped.length > 0 && <Group heading="Plans">
          {ordered.map((project, index) => scoped.includes(project) && plans[index]?.data?.map(plan => (
            <Item key={plan.id} id={`${plan.title} ${plan.id}`} icon={Workflow} note={project === current ? undefined : project.name}
              onSelect={run(() => navigate({ to: '/projects/$projectId/workflows/$workflowId', params: { projectId: project.id, workflowId: plan.id } }))}>{plan.title}</Item>
          )))}
        </Group>}
        {current !== undefined && <Group heading="Pages">
          {PAGE_GROUPS.map(group => group.pages.map(page => (
            <Item key={page.id} id={`${page.label} ${group.label}`} icon={page.icon} note={group.label}
              onSelect={run(() => navigate({ to: page.address.to, params: { projectId: current.id }, search: page.address.search as never }))}>{page.label}</Item>
          )))}
        </Group>}
        <Group heading="Projects">
          {projects.map(project => <Item key={project.id} id={`${project.name} ${project.id}`} keywords={['project', project.directory ?? '']} icon={FolderGit2}
            onSelect={run(() => navigate({ to: '/projects/$projectId', params: { projectId: project.id } }))}>{project.name}</Item>)}
          <Item id="new project" icon={Plus} onSelect={run(openNewProject)}>New project</Item>
        </Group>
        <Group heading="Go to">
          <Item id="home" icon={House} onSelect={run(() => navigate({ to: '/' }))}>Home</Item>
          <Item id="all projects" icon={FolderGit2} onSelect={run(() => navigate({ to: '/projects' }))}>All projects</Item>
          <Item id="aylul" icon={Bot} onSelect={run(() => navigate({ to: '/aylul' }))}>AYLUL</Item>
          <Item id="capabilities extensions marketplace" icon={Boxes} onSelect={run(() => navigate({ to: '/extensions' }))}>Capabilities</Item>
          <Item id="add-ons browser computer use registry docs" icon={ToyBrick} onSelect={run(() => navigate({ to: '/extensions/add-ons' }))}>Add-ons</Item>
          <Item id="shadows library plugins skills mcp" icon={Library} onSelect={run(() => navigate({ to: '/extensions/library' }))}>Shadows library</Item>
          {searching && agents.map(agent => <Item key={agent.slug} id={`${agent.name} ${agent.slug}`} keywords={['agent']} icon={Bot} note="Agent"
            onSelect={run(() => navigate({ to: '/aylul/agents/$slug/new', params: { slug: agent.slug } }))}>{agent.name}</Item>)}
        </Group>
        {panels.offered.length > 0 && <Group heading="Open beside this page">
          {panels.offered.map(panel => <Item key={panel.id} id={`${panel.title} panel`} icon={panel.icon} onSelect={run(() => panels.open(panel.id))}>{panel.title}</Item>)}
        </Group>}
        <Group heading="Settings">
          {visibleSections().map(section => <Item key={section.id} id={`${section.label} settings`} keywords={[section.group, ...section.words ?? []]} icon={Settings}
            onSelect={run(() => openSettings(section.id))}>{section.label}</Item>)}
          <Item id="hide show sidebar" icon={PanelLeft} note="Ctrl B" onSelect={run(() => window.dispatchEvent(new KeyboardEvent('keydown', { key: 'b', ctrlKey: true })))}>Hide or show the sidebar</Item>
        </Group>
      </Command.List>
    </Command>
  )
}

function Group({ heading, children }: { heading: string; children: ReactNode }) {
  return <Command.Group heading={<bdi>{heading}</bdi>} className="[&_[cmdk-group-heading]]:px-2.5 [&_[cmdk-group-heading]]:pt-2.5 [&_[cmdk-group-heading]]:pb-1 [&_[cmdk-group-heading]]:text-2xs [&_[cmdk-group-heading]]:font-medium [&_[cmdk-group-heading]]:text-faint-foreground">{children}</Command.Group>
}

function Item({ id, keywords, icon: Icon, note, onSelect, children }: {
  id: string; keywords?: string[]; icon: LucideIcon; note?: string; onSelect: () => void; children: string
}) {
  return (
    <Command.Item value={id} keywords={keywords} onSelect={onSelect}
      className="flex cursor-default items-center gap-2.5 rounded-lg px-2.5 py-2 text-sm data-[selected=true]:bg-accent data-[selected=true]:text-accent-foreground">
      <Icon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
      <span dir="auto" className="min-w-0 flex-1 truncate text-left">{children}</span>
      {note !== undefined && <bdi className="max-w-40 shrink-0 truncate text-xs text-faint-foreground">{note}</bdi>}
    </Command.Item>
  )
}
