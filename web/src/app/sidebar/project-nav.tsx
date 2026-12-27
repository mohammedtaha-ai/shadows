// One job: everything inside one project: its overview, its design, its plans and its conversations.
import { tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { Link, useLocation, useParams, useRouter } from '@tanstack/react-router'
import { Blocks, Clock, LayoutDashboard, type LucideIcon, Orbit, PencilRuler, Plus, Settings, Workflow } from 'lucide-react'
import { waitingQuery } from '@/api/design'
import { intakeQuery } from '@/api/intake'
import { matters } from '@/app/intake/words'
import { parseProjectSettingsSearch } from '@/app/navigation'
import { PAGE_GROUPS, pageAt } from '@/app/project/pages'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { buttonVariants } from '@/components/ui/button'
import { ExecutorList } from './executor-list'
import { NavFold, NavHeading } from './nav-item'
import { navIcon, navLink, navRow } from './nav-row'
import { ThreadList } from './thread-list'
import { WorkflowList } from './workflow-list'

const GROUP_ICONS: Record<'design' | 'plan', LucideIcon> = { design: PencilRuler, plan: Workflow }

export function ProjectNav({ projectId, filter }: { projectId: string; filter: string }) {
  const { threadId, workflowId } = useParams({ strict: false })
  const { pathname, search } = useLocation()
  const router = useRouter()
  const waiting = useQuery(waitingQuery(projectId)).data?.items.length ?? 0
  // Its entry is there while the reading asks something or has a report.
  const intake = matters(useQuery(intakeQuery(projectId)).data)
  const here = pageAt(pathname, (search as { view?: string }).view)
  // The galaxy page joins the list with its route.
  const galaxy = Object.hasOwn(router.routesByPath, '/projects/$projectId/galaxy')
  return (
    <div className="space-y-4">
      <div className="space-y-px">
        <Link to="/projects/$projectId" params={{ projectId }} activeOptions={{ exact: true, includeSearch: false }} activeProps={{ 'aria-current': 'page' }} className={navLink}>
          <LayoutDashboard aria-hidden className={navIcon} />{tr('shell.overview')}
        </Link>
        {galaxy && <a href={router.history.createHref(`/projects/${projectId}/galaxy`)} aria-current={pathname.endsWith('/galaxy') ? 'page' : undefined} className={navLink}
          onClick={event => {
            if (event.metaKey || event.ctrlKey || event.shiftKey) return
            event.preventDefault()
            router.history.push(`/projects/${projectId}/galaxy`)
          }}>
          <Orbit aria-hidden className={navIcon} />{tr('shell.galaxy')}
        </a>}
        <Link to="/projects/$projectId/waiting" params={{ projectId }} activeProps={{ 'aria-current': 'page' }} className={navLink}>
          <Clock aria-hidden className={navIcon} />{tr('shell.waitingForYou2')}
          {waiting > 0 && <span className="ms-auto rounded-full bg-warning/15 px-1.5 text-2xs font-semibold text-warning tabular-nums">{waiting}</span>}
        </Link>
        {PAGE_GROUPS.map(group => (
          <NavFold key={group.id} label={group.label} icon={GROUP_ICONS[group.id]} open={here?.group.id === group.id || (group.id === 'plan' && workflowId !== undefined)}>
            <ul className="space-y-px">
              {group.pages.filter(page => page.id !== 'intake' || intake || here?.page.id === 'intake').map(page => (
                <li key={page.id}>
                  <Link to={page.address.to} params={{ projectId }} search={page.address.search as never}
                    aria-current={here?.page.id === page.id ? 'page' : undefined} className={navRow(here?.page.id === page.id)}>
                    {page.label}
                  </Link>
                </li>
              ))}
            </ul>
            {group.id === 'plan' && <WorkflowList projectId={projectId} selected={workflowId} />}
          </NavFold>
        ))}
      </div>
      <div>
        <NavHeading action={
          <Tooltip>
            <TooltipTrigger render={
              <Link to="/projects/$projectId/new" params={{ projectId }} aria-label={tr('shell.newConversation')} className={buttonVariants({ variant: 'ghost', size: 'icon-xs' })}><Plus aria-hidden /></Link>
            } />
            <TooltipContent>{tr('shell.newConversation')}</TooltipContent>
          </Tooltip>
        }>{tr('shell.conversations')}</NavHeading>
        <div id={`project-${projectId}-section`}>
          <ThreadList projectId={projectId} selected={threadId} filter={filter} limit={12} />
        </div>
        <ExecutorList projectId={projectId} />
      </div>
    </div>
  )
}

/** The project's own settings, held at the foot of its sidebar. */
export function ProjectNavFoot({ projectId }: { projectId: string }) {
  const { pathname, search } = useLocation()
  const onSettings = pathname === `/projects/${projectId}/settings`
  const section = (search as { section?: string }).section
  // The Environment section joins the list once project settings know it.
  const environment = (parseProjectSettingsSearch({ section: 'environment' }).section as string | undefined) === 'environment'
  return (
    <div className="space-y-px">
      {environment && <Link to="/projects/$projectId/settings" params={{ projectId }} search={{ section: 'environment' } as never}
        aria-current={onSettings && section === 'environment' ? 'page' : undefined} className={navRow(onSettings && section === 'environment')}>
        <Blocks aria-hidden className={navIcon} />{tr('shell.environment')}
      </Link>}
      <Link to="/projects/$projectId/settings" params={{ projectId }}
        aria-current={onSettings && section !== 'environment' ? 'page' : undefined} className={navRow(onSettings && section !== 'environment')}>
        <Settings aria-hidden className={navIcon} />{tr('shell.projectSettings')}
      </Link>
    </div>
  )
}
