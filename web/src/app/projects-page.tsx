// One job: every project with the ways into it.

import { Link } from '@tanstack/react-router'
import { ArrowUpRight, LibraryBig, Plus } from 'lucide-react'
import { useOpenNewProject } from '@/app/new-project'
import { Button, buttonVariants } from '@/components/ui/button'
import { Panel } from '@/components/ui/panel'
import { Ltr, useMessages } from '@/i18n'
import { homeMessages } from './home-messages'
import { ProjectsGate } from './projects-gate'

export function ProjectsPage() {
  const t = useMessages(homeMessages)
  const openNewProject = useOpenNewProject()
  return (
    <ProjectsGate>{(projects) => (
      <div className="flex flex-1 flex-col overflow-y-auto px-4 pt-14 pb-10 sm:px-8">
        <div className="mx-auto flex w-full max-w-4xl flex-col gap-6">
          <header className="flex flex-wrap items-end justify-between gap-3">
            <div className="space-y-1">
              <h1 className="font-display text-3xl text-foreground">{t('title')}</h1>
              <p className="text-sm text-muted-foreground">{t('choose')}</p>
            </div>
            <Button onClick={openNewProject}><Plus aria-hidden />{t('newProject')}</Button>
          </header>
          <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
            {projects.map((project) => (
              <Panel key={project.id} className="flex flex-col justify-between gap-4 p-4">
                <div className="space-y-1">
                  <h2 dir="auto" className="truncate text-start text-[0.9375rem] font-medium text-foreground">
                    {project.name}
                  </h2>
                  {project.directory && (
                    <p className="truncate font-mono text-xs text-muted-foreground" title={project.directory}>
                      <Ltr>{project.directory}</Ltr>
                    </p>
                  )}
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  <Link to="/projects/$projectId/new" params={{ projectId: project.id }} className={buttonVariants({ variant: 'secondary', size: 'sm' })}>
                    {t('openPlanner')}
                    <ArrowUpRight aria-hidden className="rtl:-scale-x-100" />
                  </Link>
                  <Link to="/projects/$projectId/workspace" params={{ projectId: project.id }} className={buttonVariants({ variant: 'ghost', size: 'sm' })}>
                    <LibraryBig aria-hidden />
                    {t('designMap')}
                  </Link>
                </div>
              </Panel>
            ))}
          </div>
        </div>
      </div>
    )}</ProjectsGate>
  )
}
