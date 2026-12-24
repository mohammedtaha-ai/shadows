import { taskLabel } from '@/api/task-label'
import { useState } from 'react'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent } from '@/components/ui/dialog'
import { ConfirmPanel } from '../confirm-panel'

export function StopExecutor({ task, busy, stop, label = 'Stop' }: {
  task: number
  busy: boolean
  stop: () => void
  label?: string
}) {
  const [open, setOpen] = useState(false)
  return <>
    <Button type="button" size="sm" disabled={busy} onClick={() => setOpen(true)}>{label}</Button>
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogContent showCloseButton={false}>
        <ConfirmPanel presentation={{ kind: 'dialog' }} question={`Stop ${taskLabel(task)}?`}
          description={`The executor stops now. Its uncommitted files are set aside and put back when you start ${taskLabel(task)} again. Edits you made to the same files while it ran are set aside with them.`}
          error={null} pending={busy} cancelLabel="Keep running" confirmLabel="Stop"
          onConfirm={() => { setOpen(false); stop() }} />
      </DialogContent>
    </Dialog>
  </>
}
