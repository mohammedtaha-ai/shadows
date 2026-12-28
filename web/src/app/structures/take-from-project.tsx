// One job: start a Planner conversation in a chosen project with a ready first message asking for its
// structure. The person reads it, changes it and sends it.
import { tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { FolderGit2, ScanSearch } from 'lucide-react'
import { useState } from 'react'
import { projectsQuery } from '@/api/projects'
import { offerToNextComposer } from '@/app/conversation'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { rowClass, Rows } from '../home/section'

const MESSAGE = tr('structures.surveyThisProjectAndProposeItsStructure')

export function TakeFromProject() {
  const [open, setOpen] = useState(false)
  const projects = useQuery({ ...projectsQuery, enabled: open })
  const navigate = useNavigate()
  const listed = projects.data?.filter(project => project.assistant !== true) ?? []
  const take = (projectId: string) => {
    setOpen(false)
    offerToNextComposer({ text: MESSAGE, images: [] })
    void navigate({ to: '/projects/$projectId/new', params: { projectId } })
  }
  return <>
    <Button variant="outline" onClick={() => setOpen(true)}><ScanSearch aria-hidden />{tr('structures.takeItFromAProject')}</Button>
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{tr('structures.takeItFromAProject')}</DialogTitle>
          <DialogDescription>{tr('structures.thePlannerOpensInTheProjectYou')}</DialogDescription>
        </DialogHeader>
        {projects.data !== undefined && listed.length === 0 && <p className="text-sm text-muted-foreground">{tr('structures.noProjectsYetCreateOneFirst')}</p>}
        <Rows>{listed.map(project => <li key={project.id}>
          <button type="button" className={rowClass} onClick={() => take(project.id)}>
            <FolderGit2 aria-hidden className="size-4 text-muted-foreground" />
            <span className="min-w-0 flex-1"><bdi className="block truncate text-sm font-medium">{project.name}</bdi>
              <span className="block truncate font-mono text-[11px] text-faint-foreground"><bdi dir="ltr">{project.directory}</bdi></span></span>
          </button></li>)}</Rows>
      </DialogContent>
    </Dialog>
  </>
}
