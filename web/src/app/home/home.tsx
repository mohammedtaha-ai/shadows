// One job: the first page: what needs the person, what runs now, and where to go on.
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { Check, Plus } from 'lucide-react'
import { personQuery } from '@/api/person'
import { waitingPermissionsQuery } from '@/api/permissions'
import { useProjectEvents } from '@/stream'
import { useOpenNewProject } from '@/app/new-project'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { DaemonProblem } from '../daemon-status'
import { ErrorLine } from '../error-line'
import { useExecutions, useWaiting, useWorkProjects, workKey } from './feed'
import { FirstProject, ProjectCard } from './projects-page'
import { ExecutionRow, WaitingRow, WorkRow } from './rows'
import { Nothing, Rows, Section, rowClass } from './section'

export function Home() {
  const { status, error, refetch, isFetching, projects } = useWorkProjects()
  if (status === 'error') return (
    <div className="flex flex-1 items-center justify-center p-8">
      <DaemonProblem error={error} retry={() => void refetch()} retrying={isFetching} />
    </div>
  )
  if (projects === undefined) return <SkeletonContent label="Loading projects…" layout="cards" className="flex-1 overflow-y-auto px-8 py-8" />
  return <>
    {projects.map(project => <Follow key={project.id} projectId={project.id} />)}
    {projects.length === 0 ? <FirstProject /> : <Today />}
  </>
}

/** Keeps one project's answers fresh while the page that shows them is open. */
function Follow({ projectId }: { projectId: string }) {
  useProjectEvents(projectId)
  return null
}

function greeting(hour: number): string {
  return hour < 5 ? 'Good evening' : hour < 12 ? 'Good morning' : hour < 18 ? 'Good afternoon' : 'Good evening'
}

function Today() {
  const { projects = [] } = useWorkProjects()
  const person = useQuery(personQuery).data
  const waiting = useWaiting()
  const executions = useExecutions()
  const permissions = useQuery(waitingPermissionsQuery).data ?? []
  const openNewProject = useOpenNewProject()
  const needs = waiting.items.length + waiting.work.length + permissions.length
  return (
    <div className="flex-1 overflow-y-auto">
      <div className="mx-auto max-w-4xl space-y-8 px-4 py-8 sm:px-8 sm:py-10">
        <header className="space-y-1">
          <h1 className="text-2xl font-semibold tracking-tight">{greeting(new Date().getHours())}{person?.name ? <>, <bdi>{person.name}</bdi></> : ''}</h1>
          <p className="text-sm text-muted-foreground">
            {waiting.pending || executions.pending ? 'Reading your projects…'
              : <>{needs === 0 ? 'Nothing waits for you' : `${needs} ${needs === 1 ? 'thing waits' : 'things wait'} for you`}
                {', '}{executions.running.length === 0 ? 'and nothing is running.' : `and ${executions.running.length} ${executions.running.length === 1 ? 'executor is' : 'executors are'} running.`}</>}
          </p>
        </header>

        <Section title="Needs you" count={needs}>
          {waiting.error !== null && <ErrorLine error={waiting.error} />}
          {waiting.pending ? <SkeletonContent label="Reading what waits for you…" />
            : needs === 0 ? <Nothing><Check aria-hidden className="me-2 inline size-4 text-success" />You are all caught up.</Nothing>
              : <Rows>
                {permissions.map(request => <li key={`${request.thread_id}:${request.request_id}`}>
                  <Link to="/aylul" className={rowClass}>
                    <span className="min-w-0 flex-1">
                      <span dir="auto" className="block truncate text-left text-sm font-medium">{request.title}</span>
                      <span className="block text-xs text-muted-foreground"><bdi>{request.agent}</bdi> asks for permission</span>
                    </span>
                  </Link>
                </li>)}
                {waiting.items.map(entry => <WaitingRow key={`${entry.item.kind}:${entry.item.id}`} of={entry} named />)}
                {waiting.work.map(entry => <WorkRow key={workKey(entry.item)} of={entry} named />)}
              </Rows>}
        </Section>

        {(executions.running.length > 0 || executions.error !== null) && <Section title="Running now" count={executions.running.length}>
          {executions.error !== null && <ErrorLine error={executions.error} />}
          <Rows>{executions.running.map(entry => <ExecutionRow key={entry.item.id} of={entry} named />)}</Rows>
        </Section>}

        <Section title="Projects" count={projects.length}
          aside={<Button size="sm" variant="ghost" onClick={openNewProject}><Plus aria-hidden />New project</Button>}>
          <div className="grid gap-3 sm:grid-cols-2">
            {projects.map(project => <ProjectCard key={project.id} project={project} />)}
          </div>
        </Section>

        {executions.ended.length > 0 && <Section title="Finished lately">
          <Rows>{executions.ended.slice(0, 5).map(entry => <ExecutionRow key={entry.item.id} of={entry} named />)}</Rows>
        </Section>}
      </div>
    </div>
  )
}
