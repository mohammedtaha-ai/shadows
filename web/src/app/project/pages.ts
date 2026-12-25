// One job: a project's pages — what each is called, what it is for and where it lives. The sidebar,
// the breadcrumb, the command palette and the page's own heading all read this one list.
import {
  BookOpenText, Compass, Component, FileSearch, Flag, Gavel, Image, ListTodo, type LucideIcon, Map, Network, PanelsTopLeft, Route,
  Ruler, ScrollText, Table2, Target,
} from 'lucide-react'

type WorkspaceView = 'vision' | 'analysis' | 'map' | 'standards' | 'roadmap' | 'plans' | 'decisions'
type StateView = 'state' | 'tables' | 'screens' | 'where' | 'mockups'
type Address =
  | { to: '/projects/$projectId/workspace'; search: { view: WorkspaceView } }
  | { to: '/projects/$projectId/state'; search: { view: StateView } }
  | { to: '/projects/$projectId/agreements' | '/projects/$projectId/intake' | '/projects/$projectId/tasks' | '/projects/$projectId/map'; search?: undefined }

export interface ProjectPage {
  readonly id: string
  readonly label: string
  /** One line under the page's heading. */
  readonly about: string
  readonly icon: LucideIcon
  readonly address: Address
}
export interface ProjectPageGroup {
  readonly id: 'design' | 'plan'
  readonly label: string
  readonly pages: readonly ProjectPage[]
}

export const PAGE_GROUPS: readonly ProjectPageGroup[] = [
  { id: 'design', label: 'Analysis & Design', pages: [
    { id: 'intake', label: 'Existing code', icon: BookOpenText, about: 'What was here before Shadows, read once so plans start from what is true.',
      address: { to: '/projects/$projectId/intake' } },
    { id: 'vision', label: 'Vision', icon: Target, about: 'What the project is for, who it serves and what it must not do.',
      address: { to: '/projects/$projectId/workspace', search: { view: 'vision' } } },
    { id: 'analysis', label: 'Analysis', icon: Compass, about: 'Technologies, flows, tables, screens and identity: what is agreed and what is still open.',
      address: { to: '/projects/$projectId/workspace', search: { view: 'analysis' } } },
    { id: 'decisions', label: 'Decisions', icon: Gavel, about: 'What was settled, and why.',
      address: { to: '/projects/$projectId/workspace', search: { view: 'decisions' } } },
    { id: 'map', label: 'Project map', icon: Network, about: 'The parts the project is made of and what each one owns.',
      address: { to: '/projects/$projectId/workspace', search: { view: 'map' } } },
    { id: 'screens', label: 'Screens', icon: PanelsTopLeft, about: 'Every screen, how it is reached and what it shows.',
      address: { to: '/projects/$projectId/state', search: { view: 'screens' } } },
    { id: 'mockups', label: 'Mockups', icon: Image, about: 'What the Designer drew, revision by revision.',
      address: { to: '/projects/$projectId/state', search: { view: 'mockups' } } },
    { id: 'tables', label: 'Tables', icon: Table2, about: 'The data the project keeps and how it is related.',
      address: { to: '/projects/$projectId/state', search: { view: 'tables' } } },
    { id: 'contracts', label: 'Contracts', icon: ScrollText, about: 'What the parts promise each other over the API.',
      address: { to: '/projects/$projectId/agreements' } },
    { id: 'standards', label: 'Structure', icon: Ruler, about: 'How the code is divided, and which piece may use which.',
      address: { to: '/projects/$projectId/workspace', search: { view: 'standards' } } },
    { id: 'state', label: 'State', icon: Component, about: 'What is built, part by part, and what is missing.',
      address: { to: '/projects/$projectId/state', search: { view: 'state' } } },
    { id: 'where', label: 'Find in code', icon: FileSearch, about: 'Ask where something is done: its file, its owner and the task that made it.',
      address: { to: '/projects/$projectId/state', search: { view: 'where' } } },
  ] },
  { id: 'plan', label: 'Plan', pages: [
    { id: 'roadmap', label: 'Roadmap', icon: Flag, about: 'The outcomes ahead, in order.',
      address: { to: '/projects/$projectId/workspace', search: { view: 'roadmap' } } },
    { id: 'tasks', label: 'Tasks', icon: ListTodo, about: 'Every task of the open plans and how far it is.',
      address: { to: '/projects/$projectId/tasks' } },
    { id: 'plans', label: 'All plans', icon: Route, about: 'Each plan at its latest version, archived ones included.',
      address: { to: '/projects/$projectId/workspace', search: { view: 'plans' } } },
    { id: 'plan-map', label: 'Plan map', icon: Map, about: 'How the plans depend on each other.',
      address: { to: '/projects/$projectId/map' } },
  ] },
]

/** The page an address shows, when it is one of the list. */
export function pageAt(path: string, view: string | undefined): { page: ProjectPage; group: ProjectPageGroup } | undefined {
  const rest = path.match(/^\/projects\/[^/]+(\/.*)?$/)?.[1]
  if (rest === undefined) return undefined
  for (const group of PAGE_GROUPS) for (const page of group.pages) {
    if (page.address.to !== `/projects/$projectId${rest}`) continue
    const first = rest === '/state' ? 'state' : 'vision'
    if (page.address.search === undefined || page.address.search.view === (view ?? first)) return { page, group }
  }
  return undefined
}

export function pageById(id: string): { page: ProjectPage; group: ProjectPageGroup } {
  for (const group of PAGE_GROUPS) {
    const page = group.pages.find(entry => entry.id === id)
    if (page !== undefined) return { page, group }
  }
  throw new Error(`no project page named ${id}`)
}
