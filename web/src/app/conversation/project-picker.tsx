// One job: which project a new conversation starts in.

import { useQuery } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { ChevronDown, FolderGit2, FolderPlus } from 'lucide-react'
import { projectsQuery } from '@/api/projects'
import { useOpenNewProject } from '@/app/new-project'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuGroup, DropdownMenuItem, DropdownMenuLabel,
  DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuSeparator, DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Ltr, useMessages } from '@/i18n'
import { conversationMessages } from './conversation-messages'

/** Picking one opens its own draft: a draft's text stays with the project it was written for. */
export function ProjectPicker({ projectId }: { projectId: string }) {
  const t = useMessages(conversationMessages)
  const navigate = useNavigate()
  const openNewProject = useOpenNewProject()
  const projects = useQuery(projectsQuery).data?.filter((project) => !project.assistant)
  const picked = projects?.find((project) => project.id === projectId)
  return (
    <DropdownMenu>
      <DropdownMenuTrigger render={
        <Button variant="ghost" size="sm" title={t('project')} aria-label={`${t('project')}: ${picked?.name ?? '…'}`} className="min-w-0 shrink text-sm font-normal" />
      }>
        <FolderGit2 aria-hidden />
        <span dir="auto" className="max-w-44 truncate">{picked?.name ?? '…'}</span>
        <ChevronDown aria-hidden className="text-muted-foreground" />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" side="top" className="max-h-[min(24rem,var(--available-height))] w-72 max-w-[calc(100vw-2rem)]">
        <DropdownMenuGroup>
          <DropdownMenuLabel>{t('project')}</DropdownMenuLabel>
          <DropdownMenuRadioGroup value={projectId} onValueChange={(next: string) => {
            void navigate({ to: '/projects/$projectId/new', params: { projectId: next }, search: {} })
          }}>
            {projects?.map((project) => (
              <DropdownMenuRadioItem key={project.id} value={project.id}>
                <span className="flex min-w-0 flex-col">
                  <span dir="auto" className="truncate">{project.name}</span>
                  {project.directory != null && (
                    <span className="truncate font-mono text-2xs text-muted-foreground"><Ltr>{project.directory}</Ltr></span>
                  )}
                </span>
              </DropdownMenuRadioItem>
            ))}
          </DropdownMenuRadioGroup>
        </DropdownMenuGroup>
        <DropdownMenuSeparator />
        <DropdownMenuItem onClick={openNewProject}><FolderPlus aria-hidden />{t('newProject')}</DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
