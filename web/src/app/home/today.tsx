// One job: the day's page: what needs the person in every project, what runs now, and where to go on.
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { Check, Plus } from 'lucide-react'
import { personQuery } from '@/api/person'
import { waitingPermissionsQuery } from '@/api/permissions'
import { useProjectEvents } from '@/stream'
import { useOpenNewProject } from '@/app/new-project'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { ProjectsGate } from '../projects-gate'
import { useExecutions, useWaiting, useWorkProjects } from './feed'
import { ProjectCard } from './projects-page'
import { ExecutionRow, WaitingRow } from './rows'
import { Nothing, Rows, Section, rowClass } from './section'
import { useMessages } from '@/i18n'
import { homeMessages } from '../home-messages'

export function TodayPage() {
  return (
    <ProjectsGate>{projects => <>
      {projects.map(project => <Follow key={project.id} projectId={project.id} />)}
      <Today />
    </>}</ProjectsGate>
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
  const t = useMessages(homeMessages)
  const { projects = [] } = useWorkProjects()
  const person = useQuery(personQuery).data
  const waiting = useWaiting()
  const executions = useExecutions()
  const permissions = useQuery(waitingPermissionsQuery).data ?? []
  const openNewProject = useOpenNewProject()
  const needs = waiting.items.length + permissions.length
  const runs = executions.running.length
  return (
    <div className="flex-1 overflow-y-auto">
      <div className="mx-auto max-w-4xl space-y-8 px-4 py-8 sm:px-8 sm:py-10">
        <header className="space-y-1">
          <h1 className="font-display text-3xl text-foreground">{t(greeting(new Date().getHours()))}{person?.name ? <>{t('comma')}<bdi>{person.name}</bdi></> : ''}</h1>
          <p className="text-sm text-muted-foreground">
            {waiting.pending || executions.pending ? t('readingProjects')
              : (needs === 0 ? t('nothingWaits') : needs === 1 ? t('oneWaits') : t('manyWait', { n: needs }))
                + (runs === 0 ? t('nothingRuns') : runs === 1 ? t('oneRuns') : t('manyRun', { n: runs }))}
          </p>
        </header>

        <Section title={t('needsYou')} count={needs}>
          {waiting.error !== null && <ErrorLine error={waiting.error} />}
          {waiting.pending ? <SkeletonContent label={t('readingWaiting')} />
            : needs === 0 ? <Nothing><Check aria-hidden className="me-2 inline size-4 text-success" />{t('caughtUp')}</Nothing>
              : <Rows>
                {permissions.map(request => <li key={`${request.thread_id}:${request.request_id}`}>
                  <Link to="/aylul" className={rowClass}>
                    <span className="min-w-0 flex-1">
                      <span dir="auto" className="block truncate text-start text-sm font-medium">{request.title}</span>
                      <span className="block text-xs text-muted-foreground"><bdi>{request.agent}</bdi> {t('asksPermission')}</span>
                    </span>
                  </Link>
                </li>)}
                {waiting.items.map(entry => <WaitingRow key={`${entry.item.kind}:${entry.item.id}`} of={entry} named />)}
              </Rows>}
        </Section>

        {(executions.running.length > 0 || executions.error !== null) && <Section title={t('runningNow')} count={executions.running.length}>
          {executions.error !== null && <ErrorLine error={executions.error} />}
          <Rows>{executions.running.map(entry => <ExecutionRow key={entry.item.id} of={entry} named />)}</Rows>
        </Section>}

        <Section title={t('projects')} count={projects.length}
          aside={<Button size="sm" variant="ghost" onClick={openNewProject}><Plus aria-hidden />{t('newProject')}</Button>}>
          <div className="grid gap-3 sm:grid-cols-2">
            {projects.map(project => <ProjectCard key={project.id} project={project} />)}
          </div>
        </Section>

        {executions.ended.length > 0 && <Section title={t('finishedLately')}>
          <Rows>{executions.ended.slice(0, 5).map(entry => <ExecutionRow key={entry.item.id} of={entry} named />)}</Rows>
        </Section>}
      </div>
    </div>
  )
}
