// One job: the open project's name as the way to another project.
import { tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { ChevronsUpDown, Layers, Plus } from 'lucide-react'
import { projectsQuery } from '@/api/projects'
import { useOpenNewProject } from '@/app/new-project'
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'

export function ProjectSwitcher({ projectId }: { projectId: string }) {
  const projects = useQuery(projectsQuery).data?.filter(project => !project.assistant)
  const current = projects?.find(project => project.id === projectId)
  const navigate = useNavigate()
  const openNewProject = useOpenNewProject()
  return (
    <DropdownMenu>
      <DropdownMenuTrigger aria-label={tr('shell.switchProject')}
        className="flex h-9 min-w-0 flex-1 items-center gap-2 rounded-lg px-2 text-start outline-none hover:bg-sidebar-accent focus-visible:ring-3 focus-visible:ring-ring/50 data-[popup-open]:bg-sidebar-accent">
        <span aria-hidden className="grid size-6 shrink-0 place-items-center rounded-md bg-accent text-xs font-semibold text-accent-foreground">
          {current?.name.trim().charAt(0) ?? '…'}
        </span>
        <span dir="auto" className="min-w-0 flex-1 truncate text-sm font-semibold text-lead">{current?.name ?? '…'}</span>
        <ChevronsUpDown aria-hidden className="size-3.5 shrink-0 text-faint-foreground" />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="w-64">
        <DropdownMenuRadioGroup value={projectId} onValueChange={next => {
          if (next !== projectId) void navigate({ to: '/projects/$projectId', params: { projectId: next as string } })
        }}>
          {projects?.map(project => <DropdownMenuRadioItem key={project.id} value={project.id}>
            <bdi className="truncate">{project.name}</bdi>
          </DropdownMenuRadioItem>)}
        </DropdownMenuRadioGroup>
        <div role="separator" className="my-1 h-px bg-border" />
        <DropdownMenuItem onClick={() => void navigate({ to: '/projects' })}><Layers />{tr('shell.allProjects')}</DropdownMenuItem>
        <DropdownMenuItem onClick={openNewProject}><Plus />{tr('shell.newProject')}</DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
