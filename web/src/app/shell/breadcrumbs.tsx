// One job: where the open page is, as a path a person can climb.
import { taskLabel } from '@/api/task-label'
import { useQuery } from '@tanstack/react-query'
import { Link, useLocation, useParams } from '@tanstack/react-router'
import { ChevronRight } from 'lucide-react'
import { Fragment, type ReactNode } from 'react'
import { agentsQuery } from '@/api/aylul-profiles'
import { groupsQuery } from '@/api/groups'
import { projectsQuery } from '@/api/projects'
import { planQuery } from '@/api/workflows'
import { projectMessages } from '@/app/project/messages'
import { pageAt } from '@/app/project/pages'
import { ProjectSwitcher } from '@/app/sidebar'
import { useMessages } from '@/i18n'
import { shellMessages } from './messages'

/** `given`: a name somebody gave, which keeps its own direction; the page's own words keep the page's. */
interface Crumb { key: string; label: string; given?: true; link?: (content: ReactNode) => ReactNode; beside?: ReactNode }

function useCrumbs(): Crumb[] {
  const t = useMessages(shellMessages)
  const page = useMessages(projectMessages)
  const { pathname, search } = useLocation()
  const { projectId, workflowId, threadId, slug, groupId } = useParams({ strict: false })
  const projects = useQuery(projectsQuery)
  const plan = useQuery({ ...planQuery(workflowId ?? ''), enabled: workflowId !== undefined })
  const agents = useQuery({ ...agentsQuery, enabled: slug !== undefined })
  const groups = useQuery({ ...groupsQuery, enabled: groupId !== undefined })
  if (pathname === '/') return [{ key: 'home', label: t('newSession') }]
  if (pathname === '/today') return [{ key: 'today', label: t('today') }]
  if (pathname === '/projects') return [{ key: 'projects', label: t('projects') }]
  if (pathname.startsWith('/extensions')) {
    const root: Crumb = { key: 'capabilities', label: t('plugins') }
    return [root, { key: 'page', label: pathname.endsWith('/library') ? t('shadowsLibrary') : pathname.endsWith('/add-ons') ? t('addOns') : t('nativeClis') }]
  }
  if (pathname.startsWith('/aylul')) {
    const root: Crumb = { key: 'aylul', label: 'AYLUL', link: content => <Link to="/aylul">{content}</Link> }
    if (slug !== undefined) return [root, { key: 'agent', given: true, label: agents.data?.agents.find(a => a.slug === slug)?.name ?? slug }, { key: 'new', label: t('newConversation') }]
    if (groupId !== undefined) return [root, { key: 'group', given: true, label: groups.data?.find(g => g.id === groupId)?.name ?? t('group') }]
    return pathname === '/aylul/activity' ? [root, { key: 'activity', label: t('localActivity') }] : [{ key: 'aylul', label: 'AYLUL' }]
  }
  if (projectId === undefined) return []
  const project = projects.data?.find(entry => entry.id === projectId)
  const crumbs: Crumb[] = [{ key: 'project', given: true, label: project?.name ?? '…',
    link: content => <Link to="/projects/$projectId" params={{ projectId }}>{content}</Link>,
    beside: <ProjectSwitcher projectId={projectId} /> }]
  if (workflowId !== undefined) {
    crumbs.push({ key: 'plan', label: t('plan') }, { key: 'workflow', given: true, label: plan.data?.title ?? '…',
      link: content => <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId }}>{content}</Link> })
    const task = pathname.match(/\/tasks\/(\d+)$/)?.[1]
    if (task !== undefined) crumbs.push({ key: 'task', label: taskLabel(Number(task)) })
    return crumbs
  }
  const found = pageAt(pathname, (search as { view?: string }).view)
  if (found !== undefined) return [...crumbs, { key: 'group', label: page(found.group.label) }, { key: 'page', label: page(found.page.label) }]
  // A conversation names itself in the bar once it is read.
  if (threadId !== undefined) return [...crumbs, { key: 'page', label: t('conversation') }]
  const own = pathname.slice(`/projects/${projectId}/`.length)
  const named: Record<string, string> = {
    '': t('overview'), new: t('newConversation'), waiting: t('waiting'), settings: t('projectSettings'), galaxy: t('galaxy'),
  }
  return [...crumbs, { key: 'page', label: named[own] ?? own }]
}

export function Breadcrumbs() {
  const t = useMessages(shellMessages)
  const crumbs = useCrumbs()
  return (
    <nav aria-label={t('breadcrumb')}>
      <ol className="flex min-w-0 items-center gap-1 text-sm">
        {crumbs.map((crumb, index) => {
          const last = index === crumbs.length - 1
          const label = crumb.given ? <bdi className="truncate">{crumb.label}</bdi> : <span className="truncate">{crumb.label}</span>
          return (
            <Fragment key={crumb.key}>
              {index > 0 && <li aria-hidden className={last ? '' : 'max-sm:hidden'}><ChevronRight className="size-3.5 text-faint-foreground rtl:-scale-x-100" /></li>}
              <li aria-current={last ? 'page' : undefined}
                className={last ? 'flex min-w-0 items-center font-medium' : `flex min-w-0 shrink items-center text-muted-foreground ${index > 0 ? 'max-sm:hidden' : ''} [&_a]:flex [&_a]:min-w-0 [&_a]:hover:text-foreground`}>
                {!last && crumb.link !== undefined ? crumb.link(label) : label}
                {crumb.beside}
              </li>
            </Fragment>
          )
        })}
      </ol>
    </nav>
  )
}
