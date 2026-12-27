// One job: every project with its latest conversations, folded until asked for.

import { tr } from '@/i18n'
import { cn } from 'cn'
import { useQueries, useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { ChevronRight, Clock, Plus } from 'lucide-react'
import { waitingCount, waitingQuery } from '@/api/design'
import type { Project } from '@/api/projects'
import { projectsQuery } from '@/api/projects'
import { useProjectEvents } from '@/stream'
import { SkeletonContent } from '@/components/ui/skeleton'
import { navIcon, navLink } from './nav-row'
import { useOpenProjects } from './open-projects'
import { ThreadList } from './thread-list'

const LATEST = 5

export function ProjectList({ filter = '' }: { filter?: string }) {
  // The hidden assistant project belongs to the AYLUL workspace.
  const query = useQuery(projectsQuery)
  const allProjects = query.data?.filter((p) => !p.assistant)
  const q = filter.trim().toLowerCase()
  const projects = allProjects === undefined || q === ''
    ? allProjects
    : allProjects.filter((p) => p.name.toLowerCase().includes(q) || (p.directory?.toLowerCase().includes(q) ?? false))
  const queues = useQueries({ queries: projects?.map(project => waitingQuery(project.id)) ?? [] })
  const { isOpen, toggle } = useOpenProjects(undefined)

  if (query.isPending) return <SkeletonContent label={tr('shell.loadingProjectList')} className="px-2" />
  if (allProjects === undefined || projects === undefined) return null
  if (projects.length === 0) {
    return <p className="px-2 py-1.5 text-xs text-faint-foreground">{allProjects.length === 0 ? tr('shell.noProjectsYet') : tr('shell.noMatchingProjects')}</p>
  }

  return (
    <ul className="space-y-0.5">
      {projects.map((project, index) => {
        const open = isOpen(project.id)
        const waiting = waitingCount(queues[index]?.data)
        const sectionId = `project-${project.id}-section`
        return (
          <li key={project.id}>
            <ProjectRow project={project} open={open} waiting={waiting} sectionId={sectionId} onToggle={() => toggle(project.id)} />
            {/* Always present, so `aria-controls` names an element; filled
                only while open, so a folded project reads nothing. */}
            <div id={sectionId} className={cn(open && 'ms-[17px] mb-1.5 border-s border-sidebar-border/80 ps-1.5')}>
              {open && (
                <>
                  <Follow projectId={project.id} />
                  {waiting > 0 && <Link to="/projects/$projectId/waiting" params={{ projectId: project.id }} className={navLink}>
                    <Clock className={cn(navIcon, 'text-warning')} aria-hidden />
                    {tr('shell.waitingForYou2')}
                    <span className="ms-auto rounded-full bg-warning/15 px-1.5 text-2xs font-semibold text-warning tabular-nums">{waiting}</span>
                  </Link>}
                  <ThreadList projectId={project.id} limit={LATEST} />
                </>
              )}
            </div>
          </li>
        )
      })}
    </ul>
  )
}

/** An open project's list follows the daemon while it shows. */
function Follow({ projectId }: { projectId: string }) {
  useProjectEvents(projectId)
  return null
}

/** The arrow folds; the name goes into the project; the plus starts a conversation there. */
function ProjectRow({ project, open, waiting, sectionId, onToggle }: {
  project: Project; open: boolean; waiting: number; sectionId: string; onToggle: () => void
}) {
  return (
    <div className="group/project flex h-9 items-center rounded-lg pe-1 hover:bg-sidebar-accent">
      <button type="button" onClick={onToggle} aria-expanded={open} aria-controls={sectionId}
        className="grid size-8 shrink-0 place-items-center rounded-lg text-faint-foreground outline-none hover:text-sidebar-foreground focus-visible:ring-3 focus-visible:ring-ring/50">
        <ChevronRight aria-hidden className={cn('size-4 transition-transform', open && 'rotate-90')} />
        <span className="sr-only">{tr('shell.conversationsIn', { project: project.name })}</span>
      </button>
      <Link to="/projects/$projectId" params={{ projectId: project.id }} title={project.directory ?? undefined}
        className="flex h-full min-w-0 flex-1 items-center gap-2 rounded-lg pe-1 text-sm font-medium outline-none focus-visible:ring-3 focus-visible:ring-ring/50">
        <bdi className="truncate">{project.name}</bdi>
        {waiting > 0 && !open && <span role="img" aria-label={tr('shell.waitingForYou2')} className="size-2 shrink-0 rounded-full bg-warning" />}
      </Link>
      {/* The conversation exists once its first message is sent. */}
      <Link to="/projects/$projectId/new" params={{ projectId: project.id }} aria-label={tr('shell.newConversationIn', { project: project.name })} title={tr('shell.newConversation')}
        className="grid size-6 shrink-0 place-items-center rounded-md text-faint-foreground opacity-0 outline-none group-hover/project:opacity-100 hover:bg-accent hover:text-accent-foreground focus-visible:opacity-100 focus-visible:ring-2 focus-visible:ring-ring/50 pointer-coarse:opacity-100">
        <Plus aria-hidden className="size-3.5" />
      </Link>
    </div>
  )
}
