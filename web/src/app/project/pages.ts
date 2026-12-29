// One job: a project's pages — what each is called, what it is for and where it lives. The sidebar,
// the breadcrumb, the command palette and the page's own heading all read this one list.
import { tr } from '@/i18n'
import {
  BookOpenText, Compass, Component, FileSearch, Flag, Gavel, Image, ListTodo, type LucideIcon, Map, PanelsTopLeft, Route,
  Ruler, ScrollText, Table2, Target,
} from 'lucide-react'

type WorkspaceView = 'vision' | 'analysis' | 'standards' | 'roadmap' | 'plans' | 'decisions'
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
  { id: 'design', label: tr('project.analysisDesign'), pages: [
    { id: 'intake', label: tr('project.existingCode'), icon: BookOpenText, about: tr('project.whatWasHereBeforeShadowsReadOnce'),
      address: { to: '/projects/$projectId/intake' } },
    { id: 'vision', label: tr('project.vision'), icon: Target, about: tr('project.whatTheProjectIsForWhoIt'),
      address: { to: '/projects/$projectId/workspace', search: { view: 'vision' } } },
    { id: 'analysis', label: tr('project.analysis'), icon: Compass, about: tr('project.technologiesFlowsTablesScreensAndIdentity'),
      address: { to: '/projects/$projectId/workspace', search: { view: 'analysis' } } },
    { id: 'decisions', label: tr('project.decisions'), icon: Gavel, about: tr('project.whatWasSettledAndWhy'),
      address: { to: '/projects/$projectId/workspace', search: { view: 'decisions' } } },
    { id: 'screens', label: tr('project.screens'), icon: PanelsTopLeft, about: tr('project.everyScreenHowItIsReachedAnd'),
      address: { to: '/projects/$projectId/state', search: { view: 'screens' } } },
    { id: 'mockups', label: tr('project.mockups'), icon: Image, about: tr('project.whatTheDesignerDrewRevisionByRevision'),
      address: { to: '/projects/$projectId/state', search: { view: 'mockups' } } },
    { id: 'tables', label: tr('project.tables'), icon: Table2, about: tr('project.theDataTheProjectKeepsAndHow'),
      address: { to: '/projects/$projectId/state', search: { view: 'tables' } } },
    { id: 'contracts', label: tr('project.contracts'), icon: ScrollText, about: tr('project.whatThePartsPromiseEachOtherOver'),
      address: { to: '/projects/$projectId/agreements' } },
    { id: 'standards', label: tr('project.structure'), icon: Ruler, about: tr('project.howTheCodeIsDividedAndWhich'),
      address: { to: '/projects/$projectId/workspace', search: { view: 'standards' } } },
    { id: 'state', label: tr('project.state'), icon: Component, about: tr('project.whatIsBuiltPartByPartAnd'),
      address: { to: '/projects/$projectId/state', search: { view: 'state' } } },
    { id: 'where', label: tr('project.findInCode'), icon: FileSearch, about: tr('project.askWhereSomethingIsDoneItsFile'),
      address: { to: '/projects/$projectId/state', search: { view: 'where' } } },
  ] },
  { id: 'plan', label: tr('project.plan'), pages: [
    { id: 'roadmap', label: tr('project.roadmap'), icon: Flag, about: tr('project.theOutcomesAheadInOrder'),
      address: { to: '/projects/$projectId/workspace', search: { view: 'roadmap' } } },
    { id: 'tasks', label: tr('project.tasks'), icon: ListTodo, about: tr('project.everyTaskOfTheOpenPlansAnd'),
      address: { to: '/projects/$projectId/tasks' } },
    { id: 'plans', label: tr('project.allPlans'), icon: Route, about: tr('project.eachPlanAtItsLatestVersionArchived'),
      address: { to: '/projects/$projectId/workspace', search: { view: 'plans' } } },
    { id: 'plan-map', label: tr('project.planMap'), icon: Map, about: tr('project.howThePlansDependOnEachOther'),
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
