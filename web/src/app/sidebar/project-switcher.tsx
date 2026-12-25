// One job: the button beside the open project's name that goes to another project.
import { useQuery } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { ChevronsUpDown, Layers, Plus, RotateCw } from 'lucide-react'
import { projectsQuery } from '@/api/projects'
import { useOpenNewProject } from '@/app/new-project'
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { useMessages } from '@/i18n'
import { sidebarMessages } from './messages'

export function ProjectSwitcher({ projectId }: { projectId: string }) {
  const t = useMessages(sidebarMessages)
  const list = useQuery(projectsQuery)
  const projects = list.data?.filter(project => !project.assistant)
  const navigate = useNavigate()
  const openNewProject = useOpenNewProject()
  return (
    <DropdownMenu>
      <DropdownMenuTrigger aria-label={t('switchProject')} title={t('switchProject')}
        className="grid size-6 shrink-0 place-items-center rounded-md text-muted-foreground outline-none hover:bg-foreground/6 hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/60 data-popup-open:bg-foreground/6">
        <ChevronsUpDown aria-hidden className="size-3.5" />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="w-64">
        <DropdownMenuRadioGroup value={projectId} onValueChange={next => {
          if (next !== projectId) void navigate({ to: '/projects/$projectId', params: { projectId: next as string } })
        }}>
          {projects?.map(project => <DropdownMenuRadioItem key={project.id} value={project.id}>
            <bdi className="truncate">{project.name}</bdi>
          </DropdownMenuRadioItem>)}
        </DropdownMenuRadioGroup>
        {list.data === undefined && list.error !== null && (
          <DropdownMenuItem closeOnClick={false} onClick={() => void list.refetch()}>
            <RotateCw aria-hidden />{t('projectsUnread')} {t('retry')}
          </DropdownMenuItem>
        )}
        <div role="separator" className="my-1 h-px bg-border" />
        <DropdownMenuItem onClick={() => void navigate({ to: '/projects' })}><Layers aria-hidden />{t('allProjects')}</DropdownMenuItem>
        <DropdownMenuItem onClick={openNewProject}><Plus aria-hidden />{t('newProject')}</DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
