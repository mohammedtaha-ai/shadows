// One job: start a Planner conversation in a chosen project with a ready first message asking for its
// structure. The person reads it, changes it and sends it.
import { useQuery } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { FolderGit2, ScanSearch } from 'lucide-react'
import { useState } from 'react'
import { projectsQuery } from '@/api/projects'
import { offerToNextComposer } from '@/app/conversation'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { rowClass, Rows } from '../home/section'

const MESSAGE = `Survey this project and propose its structure.

Use the structure survey to see the folders, what they define and who uses whom. Propose the parts, the layers in each and which layer may use which, matching how the code is really divided. List the files that break your proposal and ask me about each. Only read the project; change nothing.`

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
    <Button variant="outline" onClick={() => setOpen(true)}><ScanSearch aria-hidden />Take it from a project</Button>
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Take it from a project</DialogTitle>
          <DialogDescription>The Planner opens in the project you choose with a message ready to send. The project is only read: nothing in it changes.</DialogDescription>
        </DialogHeader>
        {projects.data !== undefined && listed.length === 0 && <p className="text-sm text-muted-foreground">No projects yet. Create one first.</p>}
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
