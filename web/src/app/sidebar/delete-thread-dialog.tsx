import { useMessages } from '@/i18n'
import { sidebarMessages } from './messages'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { useLayoutEffect, useRef } from 'react'
import { type PlanningThread, removeThread } from '@/api/threads'
import { type Attempt, attemptFor } from '@/api/command-id'
import { workflowsKey } from '@/api/workflows'
import { threadsQuery } from '@/api/threads'
import { saveRemovedThreadAnswer } from '@/api/threads'
import { profileKeys } from '@/api/aylul-profiles'
import { Dialog, DialogContent } from '@/components/ui/dialog'
import { ConfirmPanel } from '../confirm-panel'
import { forgetThread } from '../kept-words'

export function DeleteThreadDialog({ thread, open, onOpenChange, isCurrent }: {
  thread: PlanningThread
  open: boolean
  onOpenChange: (open: boolean) => void
  isCurrent: boolean
}) {
  const t = useMessages(sidebarMessages)
  const queryClient = useQueryClient()
  const navigate = useNavigate()
  // A lost response retried after reopening still carries the same command.
  const pending = useRef<Attempt | null>(null)
  const current = useRef(isCurrent)
  useLayoutEffect(() => { current.current = isCurrent }, [isCurrent])
  const remove = useMutation({
    mutationFn: (commandId: string) => removeThread(thread.id, commandId),
    onSuccess: async (removed) => {
      pending.current = null
      onOpenChange(false)
      if (current.current) {
        if (thread.profile != null) await navigate({ to: '/aylul/agents/$slug/new', params: { slug: thread.profile } })
        else await navigate({ to: '/projects/$projectId/new', params: { projectId: thread.project_id } })
      }
      forgetThread(thread.id)
      await saveRemovedThreadAnswer(queryClient, removed)
      void queryClient.invalidateQueries({ queryKey: threadsQuery(thread.project_id).queryKey })
      if (thread.profile != null) void queryClient.invalidateQueries({ queryKey: profileKeys.threads(thread.profile) })
      void queryClient.invalidateQueries({ queryKey: workflowsKey })
    },
  })
  const changeOpen = (value: boolean) => {
    if (remove.isPending) return
    if (!value) remove.reset()
    onOpenChange(value)
  }
  const confirm = () => {
    pending.current = attemptFor(pending.current, { remove: thread.id })
    remove.mutate(pending.current.commandId)
  }
  return (
    <Dialog open={open} onOpenChange={changeOpen}>
      <DialogContent>
        <ConfirmPanel
          question={<>{t('deleteStart')}<span dir="auto">{thread.title}</span>{t('deleteEnd')}</>}
          description={t('deleteHelp')}
          error={remove.error} confirmLabel={t('delete')} pending={remove.isPending} pendingLabel={t('deleting')}
          cancelDisabledWhilePending onConfirm={confirm} presentation={{ kind: 'dialog' }}
        />
      </DialogContent>
    </Dialog>
  )
}
