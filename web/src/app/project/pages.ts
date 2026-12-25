// One job: a project's pages — what each is called, what it is for and where it lives. The sidebar,
// the breadcrumb, the command palette and the page's own heading all read this one list.
import {
  Compass, Component, Files, FileSearch, Flag, Gavel, Image, ListTodo, type LucideIcon, Map, Network, PanelsTopLeft, Route,
  Ruler, ScrollText, Table2, Target,
} from 'lucide-react'
import type { projectMessages } from './messages'

/** What a page or a group of pages is called, in the words of `messages.ts`. */
type Words = keyof typeof projectMessages.en

type WorkspaceView = 'vision' | 'analysis' | 'map' | 'standards' | 'roadmap' | 'plans' | 'decisions'
type StateView = 'state' | 'tables' | 'screens' | 'where' | 'mockups'
type Address =
  | { to: '/projects/$projectId/workspace'; search: { view: WorkspaceView } }
  | { to: '/projects/$projectId/state'; search: { view: StateView } }
  | { to: '/projects/$projectId/agreements' | '/projects/$projectId/tasks' | '/projects/$projectId/works' | '/projects/$projectId/map'; search?: undefined }

export interface ProjectPage {
  readonly id: string
  readonly label: Words
  /** One line under the page's heading. */
  readonly about: Words
  readonly icon: LucideIcon
  readonly address: Address
}
export interface ProjectPageGroup {
  readonly id: 'design' | 'plan'
  readonly label: Words
  readonly pages: readonly ProjectPage[]
}

export const PAGE_GROUPS: readonly ProjectPageGroup[] = [
  { id: 'design', label: 'groupDesign', pages: [
    { id: 'vision', label: 'pageVision', icon: Target, about: 'aboutVision',
      address: { to: '/projects/$projectId/workspace', search: { view: 'vision' } } },
    { id: 'analysis', label: 'pageAnalysis', icon: Compass, about: 'aboutAnalysis',
      address: { to: '/projects/$projectId/workspace', search: { view: 'analysis' } } },
    { id: 'decisions', label: 'pageDecisions', icon: Gavel, about: 'aboutDecisions',
      address: { to: '/projects/$projectId/workspace', search: { view: 'decisions' } } },
    { id: 'map', label: 'pageMap', icon: Network, about: 'aboutMap',
      address: { to: '/projects/$projectId/workspace', search: { view: 'map' } } },
    { id: 'screens', label: 'pageScreens', icon: PanelsTopLeft, about: 'aboutScreens',
      address: { to: '/projects/$projectId/state', search: { view: 'screens' } } },
    { id: 'mockups', label: 'pageMockups', icon: Image, about: 'aboutMockups',
      address: { to: '/projects/$projectId/state', search: { view: 'mockups' } } },
    { id: 'tables', label: 'pageTables', icon: Table2, about: 'aboutTables',
      address: { to: '/projects/$projectId/state', search: { view: 'tables' } } },
    { id: 'contracts', label: 'pageContracts', icon: ScrollText, about: 'aboutContracts',
      address: { to: '/projects/$projectId/agreements' } },
    { id: 'standards', label: 'pageStandards', icon: Ruler, about: 'aboutStandards',
      address: { to: '/projects/$projectId/workspace', search: { view: 'standards' } } },
    { id: 'state', label: 'pageState', icon: Component, about: 'aboutState',
      address: { to: '/projects/$projectId/state', search: { view: 'state' } } },
    { id: 'where', label: 'pageWhere', icon: FileSearch, about: 'aboutWhere',
      address: { to: '/projects/$projectId/state', search: { view: 'where' } } },
  ] },
  { id: 'plan', label: 'groupPlan', pages: [
    { id: 'roadmap', label: 'pageRoadmap', icon: Flag, about: 'aboutRoadmap',
      address: { to: '/projects/$projectId/workspace', search: { view: 'roadmap' } } },
    { id: 'tasks', label: 'pageTasks', icon: ListTodo, about: 'aboutTasks',
      address: { to: '/projects/$projectId/tasks' } },
    { id: 'works', label: 'pageWorks', icon: Files, about: 'aboutWorks',
      address: { to: '/projects/$projectId/works' } },
    { id: 'plans', label: 'pagePlans', icon: Route, about: 'aboutPlans',
      address: { to: '/projects/$projectId/workspace', search: { view: 'plans' } } },
    { id: 'plan-map', label: 'pagePlanMap', icon: Map, about: 'aboutPlanMap',
      address: { to: '/projects/$projectId/map' } },
  ] },
]

/** The page an address shows, when it is one of the list; one work's own page is part of the list of works. */
export function pageAt(path: string, view: string | undefined): { page: ProjectPage; group: ProjectPageGroup } | undefined {
  const rest = path.match(/^\/projects\/[^/]+(\/.*)?$/)?.[1]?.replace(/^\/works\/[^/]+$/, '/works')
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
