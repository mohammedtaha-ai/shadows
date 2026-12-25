// One job: the page of every project.

import { Plus } from 'lucide-react'
import { useOpenNewProject } from '@/app/new-project'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { homeMessages } from '../home-messages'
import { ProjectsGate } from '../projects-gate'
import { FollowProjects } from './follow-projects'
import { ProjectCards } from './project-cards'

export function ProjectsPage() {
  const t = useMessages(homeMessages)
  const openNewProject = useOpenNewProject()
  return (
    <ProjectsGate>{(projects) => (
      <div className="flex flex-1 flex-col overflow-y-auto px-4 pt-6 pb-10 sm:px-8">
        <FollowProjects />
        <div className="mx-auto flex w-full max-w-4xl flex-col gap-6">
          <header className="flex flex-wrap items-end justify-between gap-3">
            <div className="space-y-1">
              <h1 className="font-display text-3xl text-foreground">{t('title')}</h1>
              <p className="text-sm text-muted-foreground">{t('choose')}</p>
            </div>
            <Button onClick={openNewProject}><Plus aria-hidden />{t('newProject')}</Button>
          </header>
          <ProjectCards projects={projects} />
        </div>
      </div>
    )}</ProjectsGate>
  )
}
