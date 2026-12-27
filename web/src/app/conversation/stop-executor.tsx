import { tr } from '@/i18n'
import { taskLabel } from '@/api/task-label'
import { useState } from 'react'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent } from '@/components/ui/dialog'
import { ConfirmPanel } from '../confirm-panel'

export function StopExecutor({ task, busy, stop, label = tr('conversation.stopTurn') }: {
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
        <ConfirmPanel presentation={{ kind: 'dialog' }} question={tr('conversation.stop', { task: taskLabel(task) })}
          description={tr('conversation.theExecutorStopsNowItsUncommittedFiles', { task: taskLabel(task) })}
          error={null} pending={busy} cancelLabel={tr('conversation.keepRunning')} confirmLabel={tr('conversation.stop2')}
          onConfirm={() => { setOpen(false); stop() }} />
      </DialogContent>
    </Dialog>
  </>
}
