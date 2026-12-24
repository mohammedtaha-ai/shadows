// One job: where the open page is, as a path a person can climb.
import { useQuery } from '@tanstack/react-query'
import { Link, useLocation, useParams } from '@tanstack/react-router'
import { ChevronRight } from 'lucide-react'
import { Fragment, type ReactNode } from 'react'
import { agentsQuery } from '@/api/aylul-profiles'
import { groupsQuery } from '@/api/groups'
import { projectsQuery } from '@/api/projects'
import { planQuery } from '@/api/workflows'
import { pageAt } from '@/app/project/pages'

interface Crumb { key: string; label: string; link?: (content: ReactNode) => ReactNode }

function useCrumbs(): Crumb[] {
  const { pathname, search } = useLocation()
  const { projectId, workflowId, threadId, slug, groupId } = useParams({ strict: false })
  const projects = useQuery(projectsQuery)
  const plan = useQuery({ ...planQuery(workflowId ?? ''), enabled: workflowId !== undefined })
  const agents = useQuery({ ...agentsQuery, enabled: slug !== undefined })
  const groups = useQuery({ ...groupsQuery, enabled: groupId !== undefined })
  if (pathname === '/') return [{ key: 'home', label: 'Home' }]
  if (pathname === '/projects') return [{ key: 'projects', label: 'Projects' }]
  if (pathname.startsWith('/extensions')) {
    const root: Crumb = { key: 'capabilities', label: 'Capabilities' }
    return [root, { key: 'page', label: pathname.startsWith('/extensions/structures') ? 'Structures' : pathname.endsWith('/library') ? 'Shadows library' : pathname.endsWith('/add-ons') ? 'Add-ons' : 'Claude Code and Codex' }]
  }
  if (pathname.startsWith('/aylul')) {
    const root: Crumb = { key: 'aylul', label: 'AYLUL', link: content => <Link to="/aylul">{content}</Link> }
    if (slug !== undefined) return [root, { key: 'agent', label: agents.data?.agents.find(a => a.slug === slug)?.name ?? slug }, { key: 'new', label: 'New conversation' }]
    if (groupId !== undefined) return [root, { key: 'group', label: groups.data?.find(g => g.id === groupId)?.name ?? 'Group' }]
    return pathname === '/aylul/activity' ? [root, { key: 'activity', label: 'Local activity' }] : [{ key: 'aylul', label: 'AYLUL' }]
  }
  if (projectId === undefined) return []
  const project = projects.data?.find(entry => entry.id === projectId)
  const crumbs: Crumb[] = [{ key: 'project', label: project?.name ?? '…',
    link: content => <Link to="/projects/$projectId" params={{ projectId }}>{content}</Link> }]
  if (workflowId !== undefined) {
    crumbs.push({ key: 'plan', label: 'Plan' }, { key: 'workflow', label: plan.data?.title ?? '…',
      link: content => <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId }}>{content}</Link> })
    const task = pathname.match(/\/tasks\/(\d+)$/)?.[1]
    if (task !== undefined) crumbs.push({ key: 'task', label: `T${task}` })
    return crumbs
  }
  const found = pageAt(pathname, (search as { view?: string }).view)
  if (found !== undefined) return [...crumbs, { key: 'group', label: found.group.label }, { key: 'page', label: found.page.label }]
  // A conversation names itself in the bar once it is read.
  if (threadId !== undefined) return [...crumbs, { key: 'page', label: 'Conversation' }]
  const own = pathname.slice(`/projects/${projectId}/`.length)
  const named: Record<string, string> = {
    '': 'Overview', new: 'New conversation', waiting: 'Waiting for you', settings: 'Project settings', galaxy: 'Galaxy',
  }
  return [...crumbs, { key: 'page', label: named[own] ?? own }]
}

export function Breadcrumbs() {
  const crumbs = useCrumbs()
  return (
    <nav aria-label="Breadcrumb">
      <ol className="flex min-w-0 items-center gap-1 text-sm">
        {crumbs.map((crumb, index) => {
          const last = index === crumbs.length - 1
          const label = <bdi className="block truncate">{crumb.label}</bdi>
          return (
            <Fragment key={crumb.key}>
              {index > 0 && <li aria-hidden className={last ? '' : 'max-sm:hidden'}><ChevronRight className="size-3.5 text-faint-foreground" /></li>}
              <li aria-current={last ? 'page' : undefined}
                className={last ? 'min-w-0 truncate font-medium' : `min-w-0 shrink truncate text-muted-foreground ${index > 0 ? 'max-sm:hidden' : ''} [&_a]:hover:text-foreground`}>
                {!last && crumb.link !== undefined ? crumb.link(label) : label}
              </li>
            </Fragment>
          )
        })}
      </ol>
    </nav>
  )
}
