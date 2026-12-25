// One job: the day's page: how every project stands, in full, and where to go on.
import { useQuery } from '@tanstack/react-query'
import { Plus } from 'lucide-react'
import { personQuery } from '@/api/person'
import { useOpenNewProject } from '@/app/new-project'
import { StopAllButton } from '@/app/stop-all'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { homeMessages } from '../home-messages'
import { ProjectsGate } from '../projects-gate'
import { DaySections } from './day-sections'
import { useStanding, useWorkProjects } from './feed'
import { FinishedSection } from './finished-section'
import { FollowProjects } from './follow-projects'
import { ProjectCard } from './projects-page'
import { useRowReturn } from './row-return'
import { Section } from './section'
import { StandingLine } from './standing-line'

export function TodayPage() {
  const { projects, error } = useWorkProjects()
  const { day } = useStanding()
  // Without a project (or a daemon that names them) and with nothing to tell, the one next step is the whole page.
  const bare = projects === undefined ? error !== null && day === undefined : projects.length === 0 && day?.clear === true
  return (
    <>
      <FollowProjects />
      {bare ? <ProjectsGate>{() => null}</ProjectsGate> : <Today />}
    </>
  )
}

function greeting(hour: number) {
  return hour < 5 ? 'goodEvening' : hour < 12 ? 'goodMorning' : hour < 18 ? 'goodAfternoon' : 'goodEvening'
}

function Today() {
  const t = useMessages(homeMessages)
  const { projects = [] } = useWorkProjects()
  const person = useQuery(personQuery).data
  const standing = useStanding()
  const openNewProject = useOpenNewProject()
  useRowReturn()
  return (
    <div className="flex-1 overflow-y-auto">
      <div className="mx-auto max-w-4xl space-y-8 px-4 py-8 sm:px-8 sm:py-10">
        <header className="space-y-1.5">
          <h1 className="font-display text-3xl text-foreground">{t(greeting(new Date().getHours()))}{person?.name ? <>{t('comma')}<bdi>{person.name}</bdi></> : ''}</h1>
          <StandingLine standing={standing} on="today" />
        </header>
        {standing.day === undefined && standing.read.error === null && <SkeletonContent label={t('dayReading')} />}
        {standing.day !== undefined && <DaySections day={standing.day} named workingAside={<StopAllButton />} />}

        <Section title={t('projects')} count={projects.length}
          aside={projects.length > 0 ? <Button size="sm" variant="ghost" onClick={openNewProject}><Plus aria-hidden />{t('newProject')}</Button> : undefined}>
          {projects.length === 0
            ? <ProjectsGate pending={<SkeletonContent label={t('loading')} />}>{() => null}</ProjectsGate>
            : <div className="grid gap-3 sm:grid-cols-2">
              {projects.map(project => <ProjectCard key={project.id} project={project} />)}
            </div>}
        </Section>

        {(standing.day !== undefined || standing.read.error !== null) && <FinishedSection day={standing.day} />}
      </div>
    </div>
  )
}
