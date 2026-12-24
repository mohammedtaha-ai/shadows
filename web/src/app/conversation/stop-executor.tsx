import { taskLabel } from '@/api/task-label'
import { useState } from 'react'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent } from '@/components/ui/dialog'
import { useMessages } from '@/i18n'
import { ConfirmPanel } from '../confirm-panel'
import { conversationMessages } from './conversation-messages'

export function StopExecutor({ task, busy, stop, label }: {
  task: number
  busy: boolean
  stop: () => void
  label?: string
}) {
  const t = useMessages(conversationMessages)
  const [open, setOpen] = useState(false)
  return <>
    <Button type="button" size="sm" disabled={busy} onClick={() => setOpen(true)}>{label ?? t('stop')}</Button>
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogContent showCloseButton={false}>
        <ConfirmPanel presentation={{ kind: 'dialog' }} question={t('stopQuestion', { task: taskLabel(task) })}
          description={t('stopDescription', { task: taskLabel(task) })}
          error={null} pending={busy} cancelLabel={t('keepRunning')} confirmLabel={t('stop')}
          onConfirm={() => { setOpen(false); stop() }} />
      </DialogContent>
    </Dialog>
  </>
}
