// One job: the day's page: what needs the person in every project, what runs now, and where to go on.
import { useQuery } from '@tanstack/react-query'
import { Check, Plus } from 'lucide-react'
import { personQuery } from '@/api/person'
import { projectsQuery } from '@/api/projects'
import { useProjectEvents } from '@/stream'
import { useOpenNewProject } from '@/app/new-project'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { ProjectsGate } from '../projects-gate'
import { type Reading, useExecutions, useNeeds, useWorkProjects } from './feed'
import { PermissionRow } from './permission-row'
import { ProjectCard } from './projects-page'
import { ExecutionRow, WaitingRow } from './rows'
import { Nothing, Rows, Section } from './section'
import { useMessages } from '@/i18n'
import { homeMessages } from '../home-messages'

export function TodayPage() {
  // AYLUL's hidden project is followed too: its stream says when its agents' requests change.
  const { data } = useQuery(projectsQuery)
  return (
    <>
      {data?.map(project => <Follow key={project.id} projectId={project.id} />)}
      <Today />
    </>
  )
}

/** Keeps one project's answers fresh while the page that shows them is open. */
function Follow({ projectId }: { projectId: string }) {
  useProjectEvents(projectId)
  return null
}

function greeting(hour: number) {
  return hour < 5 ? 'goodEvening' : hour < 12 ? 'goodMorning' : hour < 18 ? 'goodAfternoon' : 'goodEvening'
}

function Today() {
  const { projects, error } = useWorkProjects()
  const needs = useNeeds()
  // Without a project (or a daemon that names them) and with nothing waiting, the one next step is the whole page.
  const bare = projects === undefined ? error !== null : projects.length === 0 && needs.known
  return bare && needs.count === 0 ? <ProjectsGate>{() => null}</ProjectsGate> : <Day />
}

function Day() {
  const t = useMessages(homeMessages)
  const { projects = [] } = useWorkProjects()
  const person = useQuery(personQuery).data
  const needs = useNeeds()
  const executions = useExecutions()
  const openNewProject = useOpenNewProject()
  const runs = executions.running.length
  // The list of projects feeds both sections: its failure is said once, where it is met first.
  const runsError = executions.error === needs.error ? null : executions.error

  /** What a count may claim: a total only once everything was read, never "nothing" before that. */
  const claim = ({ known, error }: Reading, count: number, said: string, unread: string, coming: string) =>
    known ? t('sentence', { said })
      : count > 0 ? t(error !== null ? 'notAllRead' : 'soFar', { said })
        : error !== null ? unread : coming
  const untold = needs.count === 0 && runs === 0 && needs.pending && executions.pending && needs.error === null && executions.error === null

  return (
    <div className="flex-1 overflow-y-auto">
      <div className="mx-auto max-w-4xl space-y-8 px-4 py-8 sm:px-8 sm:py-10">
        <header className="space-y-1">
          <h1 className="font-display text-3xl text-foreground">{t(greeting(new Date().getHours()))}{person?.name ? <>{t('comma')}<bdi>{person.name}</bdi></> : ''}</h1>
          <p className="text-sm text-muted-foreground">
            {untold ? t('readingProjects') : <>
              {claim(needs, needs.count, needs.count === 0 ? t('nothingWaits') : needs.count === 1 ? t('oneWaits') : t('manyWait', { n: needs.count }), t('needsUnread'), t('readingWaiting'))}
              {' '}
              {claim(executions, runs, runs === 0 ? t('nothingRuns') : runs === 1 ? t('oneRuns') : t('manyRun', { n: runs }), t('runsUnread'), t('readingRuns'))}
            </>}
          </p>
        </header>

        <Section title={t('needsYou')} count={needs.count}>
          {needs.count > 0 && <Rows>
            {needs.permissions.map(request => <PermissionRow key={`${request.thread_id}:${request.request_id}`} request={request} />)}
            {needs.items.map(entry => <WaitingRow key={`${entry.item.kind}:${entry.item.id}`} of={entry} named />)}
          </Rows>}
          {needs.error !== null && <ErrorLine error={needs.error} onRetry={needs.retry} />}
          {needs.pending && <SkeletonContent label={t('readingWaiting')} />}
          {needs.known && needs.count === 0 && <Nothing><Check aria-hidden className="me-2 inline size-4 text-success" />{t('caughtUp')}</Nothing>}
        </Section>

        {(runs > 0 || runsError !== null || executions.pending) && <Section title={t('runningNow')} count={runs}>
          {runs > 0 && <Rows>{executions.running.map(entry => <ExecutionRow key={entry.item.id} of={entry} named />)}</Rows>}
          {runsError !== null && <ErrorLine error={runsError} onRetry={executions.retry} />}
          {executions.pending && <SkeletonContent label={t('readingRuns')} />}
        </Section>}

        <Section title={t('projects')} count={projects.length}
          aside={projects.length > 0 ? <Button size="sm" variant="ghost" onClick={openNewProject}><Plus aria-hidden />{t('newProject')}</Button> : undefined}>
          {projects.length === 0
            ? <ProjectsGate pending={<SkeletonContent label={t('loading')} />}>{() => null}</ProjectsGate>
            : <div className="grid gap-3 sm:grid-cols-2">
              {projects.map(project => <ProjectCard key={project.id} project={project} />)}
            </div>}
        </Section>

        {executions.ended.length > 0 && <Section title={t('finishedLately')}>
          <Rows>{executions.ended.slice(0, 5).map(entry => <ExecutionRow key={entry.item.id} of={entry} named />)}</Rows>
        </Section>}
      </div>
    </div>
  )
}
