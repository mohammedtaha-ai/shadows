// One job: the app's routes.
//
// Code-based rather than file-based: file-based routing needs the router's
// Vite plugin and a generated route tree, which earn their place when routes
// are many. Each open thing is a URL, so a reload restores it: nothing open, a
// new conversation's draft, a conversation, a plan version, a project's
// settings, the global settings.

import {
  createRootRoute, createRoute, createRouter, createHashHistory, lazyRouteComponent, redirect,
} from '@tanstack/react-router'
import {capabilities} from '@/desktop'
import { Home } from './app/home/home'
import { PagePending } from './app/page-pending'
import { Shell } from './app/shell/shell'
import { parseProjectSettingsSearch, readExtensionReturn, type ExtensionReturn } from '@/app/navigation'
import { LIBRARY_SECTION, readSettingsSearch } from '@/app/settings'

// Each page loads when it is first opened, so the first load carries only the
// shell (vite's 500 kB chunk warning).
const ConversationRoute = lazyRouteComponent(() => import('./app/conversation/conversation'), 'ConversationRoute')
const DraftRoute = lazyRouteComponent(() => import('./app/conversation/draft'), 'DraftRoute')
const WorkspacePage = lazyRouteComponent(() => import('./app/design/workspace-page'), 'WorkspacePage')
const WaitingPage = lazyRouteComponent(() => import('./app/design/waiting-page'), 'WaitingPage')
const ExtensionsPage = lazyRouteComponent(() => import('./app/extensions/extensions-page'), 'ExtensionsPage')
const ProjectSettings = lazyRouteComponent(() => import('./app/project-settings/project-settings'), 'ProjectSettings')
const ProjectsPage = lazyRouteComponent(() => import('./app/home/projects-page'), 'ProjectsPage')
const ProjectOverview = lazyRouteComponent(() => import('./app/project/overview'), 'ProjectOverview')
const TasksPage = lazyRouteComponent(() => import('./app/project/tasks-page'), 'TasksPage')
const AddOnsPage = lazyRouteComponent(() => import('./app/extensions/add-ons-page'), 'AddOnsPage')
const LibraryPage = lazyRouteComponent(() => import('./app/extensions/library-page'), 'LibraryPage')
const StructuresPage = lazyRouteComponent(() => import('./app/structures/library-page'), 'StructuresPage')
const StructurePage = lazyRouteComponent(() => import('./app/structures/structure-page'), 'StructurePage')
const PlanPage = lazyRouteComponent(() => import('./app/workflows/plan-page'), 'PlanPage')
const PlanMapPage = lazyRouteComponent(() => import('./app/workflows/plan-map'), 'PlanMapPage')
const TaskPage = lazyRouteComponent(() => import('./app/tasks/task-page'), 'TaskPage')
const AgreementsPage = lazyRouteComponent(() => import('./app/agreements/agreements-page'), 'AgreementsPage')
const IntakePage = lazyRouteComponent(() => import('./app/intake/intake-page'), 'IntakePage')
const GalaxyPage = lazyRouteComponent(() => import('./app/galaxy/galaxy-page'), 'GalaxyPage')
const ProjectStatePage = lazyRouteComponent(() => import('./app/project-state/state-page'), 'ProjectStatePage')

const Activity = lazyRouteComponent(() => import('./app/desktop/activity'), 'Activity')
const AylulHome = lazyRouteComponent(() => import('./app/agents/home'), 'AylulHome')
const AgentDraftRoute = lazyRouteComponent(() => import('./app/conversation/draft'), 'AgentDraftRoute')
const GroupPage = lazyRouteComponent(() => import('./app/groups/group-page'), 'GroupPage')

const rootRoute = createRootRoute({
  component: Shell,
  validateSearch: readSettingsSearch,
  beforeLoad: ({ search }) => {
    if ((search.settings as string | undefined) === LIBRARY_SECTION) {
      throw redirect({ to: '/extensions/library', search: { settings: undefined, agent: undefined }, replace: true })
    }
  },
})

const homeRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/',
  component: Home,
})

const projectsRoute = createRoute({ getParentRoute: () => rootRoute, path: '/projects', component: ProjectsPage })

const projectRoute = createRoute({ getParentRoute: () => rootRoute, path: '/projects/$projectId', component: ProjectOverview })

const tasksRoute = createRoute({ getParentRoute: () => rootRoute, path: '/projects/$projectId/tasks', component: TasksPage })

type DraftSearch = {
  plan?: string; anchor?: string; role?: 'ui_ux'
  screen_id?: string; screen_revision?: number
  workflow_id?: string; version?: number; task?: number
  invalidDesign?: boolean
}

function draftSearch(s: Record<string, unknown>): DraftSearch {
  const design = ['role','screen_id','screen_revision','workflow_id','version','task'].some(k => s[k] != null)
  if (!design) return {
    plan: typeof s.plan === 'string' ? s.plan : undefined,
    anchor: typeof s.anchor === 'string' && /^(part|outcome):[^:\s]+$/u.test(s.anchor) ? s.anchor : undefined,
  }
  const positive = (n: unknown) => typeof n === 'number' && Number.isSafeInteger(n) && n > 0
  const screen = s.screen_id != null || s.screen_revision != null
  const task = s.workflow_id != null || s.version != null || s.task != null
  const valid = s.role === 'ui_ux' && s.plan == null && s.anchor == null &&
    (!screen || (typeof s.screen_id === 'string' && !!s.screen_id.trim() && positive(s.screen_revision))) &&
    (!task || (typeof s.workflow_id === 'string' && !!s.workflow_id.trim() && positive(s.version) && positive(s.task)))
  if (!valid) return { role: 'ui_ux', invalidDesign: true }
  return { role: 'ui_ux',
    ...(screen ? { screen_id: String(s.screen_id), screen_revision: Number(s.screen_revision) } : {}),
    ...(task ? { workflow_id: String(s.workflow_id), version: Number(s.version), task: Number(s.task) } : {}),
  }
}

const draftRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/projects/$projectId/new',
  validateSearch: draftSearch,
  component: DraftRoute,
})

const threadRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/projects/$projectId/threads/$threadId',
  component: ConversationRoute,
})

const planRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/projects/$projectId/workflows/$workflowId',
  validateSearch: (search: Record<string, unknown>): { task?: number; selected?: number; phases?: boolean; invalidTask?: boolean } => {
    const positive = (value: unknown) => {
      const n = typeof value === 'number' ? value : typeof value === 'string' && /^\d+$/u.test(value) ? Number(value) : NaN
      return Number.isSafeInteger(n) && n > 0 ? n : undefined
    }
    return { task: positive(search.task), selected: positive(search.selected), phases: search.phases === true || undefined,
      invalidTask: search.task !== undefined && positive(search.task) === undefined || undefined }
  },
  component: PlanPage,
})

const taskRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task',
  component: TaskPage,
})

const planMapRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/projects/$projectId/map',
  component: PlanMapPage,
})

const settingsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/projects/$projectId/settings',
  validateSearch: parseProjectSettingsSearch,
  component: ProjectSettings,
})

const extensionsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/extensions',
  validateSearch: (search: Record<string, unknown>): {
    cli?: 'claude-code' | 'codex'; tab?: 'marketplace' | 'installed' | 'skills' | 'mcp'; q?: string; item?: string
    marketplace?: string; order?: 'installs'
    project?: string; profile?: string; agent_role?: 'planner' | 'ui_ux'
    origin?: ExtensionReturn
  } => ({
    origin: typeof search.origin === 'object' && search.origin !== null
      ? readExtensionReturn(search.origin as Record<string, unknown>) : undefined,
    project: typeof search.project === 'string' && search.project ? search.project : undefined,
    profile: typeof search.profile === 'string' && search.profile ? search.profile : undefined,
    agent_role: search.agent_role === 'planner' || search.agent_role === 'ui_ux' ? search.agent_role : undefined,
    cli: search.cli === 'codex' || search.cli === 'claude-code' ? search.cli : undefined,
    tab: search.tab === 'installed' || search.tab === 'skills' || search.tab === 'mcp' || search.tab === 'marketplace' ? search.tab : undefined,
    q: typeof search.q === 'string' && search.q.trim() !== '' ? search.q.slice(0, 160) : undefined,
    item: typeof search.item === 'string' && search.item !== '' && search.item.length <= 1024 ? search.item : undefined,
    marketplace: typeof search.marketplace === 'string' && search.marketplace !== '' && search.marketplace.length <= 1024 ? search.marketplace : undefined,
    order: search.order === 'installs' ? search.order : undefined,
  }),
  component: ExtensionsPage,
})

const addOnsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/extensions/add-ons',
  validateSearch: (search: Record<string, unknown>): { project?: string } => ({
    project: typeof search.project === 'string' && search.project ? search.project : undefined,
  }),
  component: AddOnsPage,
})

const libraryRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/extensions/library',
  validateSearch: (search: Record<string, unknown>): { kind?: 'plugin' | 'skill' | 'mcp' } => ({
    kind: search.kind === 'plugin' || search.kind === 'skill' || search.kind === 'mcp' ? search.kind : undefined,
  }),
  component: LibraryPage,
})

const structuresRoute = createRoute({ getParentRoute: () => rootRoute, path: '/extensions/structures', component: StructuresPage })
const structureRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/extensions/structures/$structureId',
  validateSearch: (search: Record<string, unknown>): { number?: number } => ({
    number: typeof search.number === 'number' && Number.isSafeInteger(search.number) && search.number > 0 ? search.number : undefined,
  }),
  component: StructurePage,
})

const capabilitiesRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/capabilities',
  beforeLoad: () => { throw redirect({ to: '/extensions', replace: true }) },
})

const workspaceRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/projects/$projectId/workspace',
  validateSearch: (search: Record<string, unknown>): { view?: 'vision' | 'analysis' | 'map' | 'standards' | 'roadmap' | 'plans' | 'decisions'; part?: string; outcome?: string } => ({
    view: search.view === 'analysis' || search.view === 'map' || search.view === 'standards' || search.view === 'roadmap' || search.view === 'plans' || search.view === 'decisions' ? search.view : 'vision',
    part: typeof search.part === 'string' ? search.part : undefined,
    outcome: typeof search.outcome === 'string' ? search.outcome : undefined,
  }),
  // The Project map page is gone: its address leads into the galaxy at the same part.
  beforeLoad: ({ search, params }) => {
    if (search.view !== 'map') return
    const at = search.part === undefined ? undefined : `part:${search.part}`
    throw redirect({ to: '/projects/$projectId/galaxy', params, search: { view: '2d', in: at, node: at }, replace: true })
  },
  component: WorkspacePage,
})
const agreementsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/projects/$projectId/agreements',
  validateSearch: (search: Record<string, unknown>): { agreement?: string; version?: number } => ({
    agreement: typeof search.agreement === 'string' ? search.agreement : undefined,
    version: typeof search.version === 'number' && Number.isInteger(search.version) && search.version > 0 ? search.version : undefined,
  }),
  component: AgreementsPage,
})

const waitingRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/projects/$projectId/waiting',
  component: WaitingPage,
})

const stateRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/projects/$projectId/state',
  validateSearch: (search: Record<string, unknown>): {
    view?: 'state' | 'tables' | 'screens' | 'where' | 'mockups'; part?: string; element?: string
    removed?: boolean; topic?: string; mockup_id?: string; revision?: number
  } => ({
    view: search.view === 'tables' || search.view === 'screens' || search.view === 'where' || search.view === 'mockups' ? search.view : 'state',
    part: typeof search.part === 'string' ? search.part : undefined,
    element: typeof search.element === 'string' ? search.element : undefined,
    removed: search.removed === true || search.removed === 'true' ? true : undefined,
    topic: typeof search.topic === 'string' ? search.topic : undefined,
    mockup_id: typeof search.mockup_id === 'string' ? search.mockup_id : undefined,
    revision: typeof search.revision === 'number' && Number.isSafeInteger(search.revision) && search.revision > 0
      ? search.revision : undefined,
  }),
  component: ProjectStatePage,
})

const galaxyRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/projects/$projectId/galaxy',
  // `in` is what the 2D form is drawn from inside; `node` is what is selected.
  validateSearch: (search: Record<string, unknown>): { node?: string; in?: string; view?: '2d' | '3d' | 'list' } => ({
    node: typeof search.node === 'string' && search.node !== '' ? search.node : undefined,
    in: typeof search.in === 'string' && search.in !== '' ? search.in : undefined,
    view: search.view === '2d' || search.view === '3d' || search.view === 'list' ? search.view : undefined,
  }),
  component: GalaxyPage,
})

const intakeRoute = createRoute({ getParentRoute: () => rootRoute, path: '/projects/$projectId/intake', component: IntakePage })

const appSettingsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/settings',
  beforeLoad: () => { throw redirect({ to: '/', search: { settings: 'general' }, replace: true }) },
})

const aylulHomeRoute = createRoute({ getParentRoute: () => rootRoute, path: '/aylul', component: AylulHome })
const agentDraftRoute = createRoute({ getParentRoute: () => rootRoute, path: '/aylul/agents/$slug/new', component: AgentDraftRoute })
const groupRoute = createRoute({ getParentRoute: () => rootRoute, path: '/aylul/groups/$groupId', component: GroupPage })

const activityRoute=createRoute({getParentRoute:()=>rootRoute,path:'/aylul/activity',component:Activity})
export const router = createRouter({
  ...(capabilities.hashRouting?{history:createHashHistory()}:{}),
  defaultPendingComponent: PagePending,
  defaultPendingMs: 150,
  routeTree: rootRoute.addChildren([
    homeRoute,
    activityRoute,
    aylulHomeRoute,
    agentDraftRoute,
    groupRoute,
    projectsRoute,
    projectRoute,
    tasksRoute,
    draftRoute,
    threadRoute,
    planRoute,
    taskRoute,
    planMapRoute,
    settingsRoute,
    extensionsRoute,
    addOnsRoute,
    libraryRoute,
    structuresRoute,
    structureRoute,
    capabilitiesRoute,
    workspaceRoute,
    waitingRoute,
    agreementsRoute,
    stateRoute,
    galaxyRoute,
    intakeRoute,
    appSettingsRoute,
  ]),
})

declare module '@tanstack/react-router' {
  interface Register {
    router: typeof router
  }
}
