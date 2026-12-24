// One job: the sidebar's projects as groups — each folds open to its
// conversations and its tools, and opens a new conversation from its heading.

import { useQueries, useQuery } from '@tanstack/react-query'
import { Link, useParams } from '@tanstack/react-router'
import { Plus } from 'lucide-react'
import { waitingQuery } from '@/api/design'
import type { Project } from '@/api/projects'
import { projectsQuery } from '@/api/projects'
import { threadsQuery } from '@/api/threads'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { useProjectEvents } from '@/stream'
import { sidebarMessages } from './messages'
import { useOpenProjects } from './open-projects'
import { ProjectTools, WaitingLink } from './project-tools'
import { SectionHeading } from './section-heading'
import { ThreadList } from './thread-list'

export function ProjectList({ filter = '' }: { filter?: string }) {
  const t = useMessages(sidebarMessages)
  // The hidden assistant project belongs to the AYLUL workspace.
  const query = useQuery(projectsQuery)
  const allProjects = query.data?.filter((p) => !p.assistant)
  const q = filter.trim().toLowerCase()
  // Conversations are searched too, so a folded project's list is read while a search is on.
  const threads = useQueries({
    queries: (allProjects ?? []).map((project) => ({ ...threadsQuery(project.id), enabled: q !== '' })),
  })
  const found = allProjects?.map((project, index) => {
    const named = q === '' || project.name.toLowerCase().includes(q) || (project.directory?.toLowerCase().includes(q) ?? false)
    const talks = !named && threads[index]?.data?.some((thread) => thread.title.toLowerCase().includes(q)) === true
    return { project, named, talks }
  }).filter(({ named, talks }) => named || talks)
  const queues = useQueries({ queries: found?.map(({ project }) => waitingQuery(project.id)) ?? [] })
  const { projectId, threadId, workflowId } = useParams({ strict: false })
  const { isOpen, toggle } = useOpenProjects(projectId)

  if (query.isPending) return <SkeletonContent label={t('loadingProjects')} className="px-2.5" />
  if (allProjects === undefined || found === undefined) return null
  if (allProjects.length === 0) return <EmptyLine>{t('noProjects')}</EmptyLine>
  if (found.length === 0) return <EmptyLine>{t('noMatching')}</EmptyLine>

  return (
    <ul className="space-y-3">
      {found.map(({ project, talks }, index) => {
        const waiting = queues[index]?.data?.items.length ?? 0
        const sectionId = `project-${project.id}-section`
        const inUrl = project.id === projectId
        const open = isOpen(project.id) || talks
        return (
          <li key={project.id}>
            {/* The heading folds its project and never navigates, so folding the
                project that holds the open conversation keeps that conversation. */}
            <SectionHeading
              label={project.name}
              title={project.directory ?? undefined}
              open={open}
              current={inUrl}
              controls={sectionId}
              onToggle={() => toggle(project.id)}
              mark={waiting > 0 && !open && <span role="img" aria-label={t('waitingForYou')} className="size-2 shrink-0 rounded-full bg-warning" />}
              action={<NewConversationLink project={project} />}
            />
            {/* Always present, so `aria-controls` names an element; filled
                only while open, so a folded project reads nothing. */}
            <div id={sectionId} role="group" aria-label={project.name}>
              {open && (
                <OpenProject
                  project={project}
                  waiting={waiting}
                  match={talks ? q : ''}
                  thread={inUrl ? threadId : undefined}
                  workflow={inUrl ? workflowId : undefined}
                  inUrl={inUrl}
                />
              )}
            </div>
          </li>
        )
      })}
    </ul>
  )
}

function OpenProject({ project, waiting, match, thread, workflow, inUrl }: {
  project: Project
  waiting: number
  match: string
  thread?: string
  workflow?: string
  inUrl: boolean
}) {
  // Its conversations and plans are not polled: the project's stream refreshes them.
  useProjectEvents(project.id)
  return (
    <>
      {waiting > 0 && match === '' && <WaitingLink projectId={project.id} waiting={waiting} />}
      <ThreadList projectId={project.id} selected={thread} match={match} />
      {match === '' && <ProjectTools key={String(inUrl)} projectId={project.id} waiting={waiting} workflow={workflow} startOpen={inUrl} />}
    </>
  )
}

function EmptyLine({ children }: { children: string }) {
  return <p className="px-2.5 py-1.5 text-xs text-muted-foreground">{children}</p>
}

/** Opens a draft: the conversation exists once its first message is sent. */
function NewConversationLink({ project }: { project: Project }) {
  const t = useMessages(sidebarMessages)
  return (
    <Link
      to="/projects/$projectId/new"
      params={{ projectId: project.id }}
      aria-label={t('newConversationIn', { name: project.name })}
      title={t('newConversation')}
      className="rounded-md p-1 text-muted-foreground outline-none hover:bg-foreground/8 hover:text-sidebar-foreground focus-visible:ring-2 focus-visible:ring-ring/60"
    >
      <Plus aria-hidden className="size-4" />
    </Link>
  )
}
