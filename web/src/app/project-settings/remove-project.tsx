// Only a project with no live conversation can go: with any, Remove is off
// and points to Delete in the sidebar. The daemon checks
// again, and a conversation started elsewhere in the meantime comes back as
// `PROJECT_HAS_THREADS`, shown in the dialog.

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { Trash2 } from 'lucide-react'
import { useRef, useState } from 'react'
import { type Project, removeProject } from '@/api/projects'
import { type Attempt, attemptFor } from '@/api/command-id'
import { projectsQuery } from '@/api/projects'
import { threadsQuery } from '@/api/threads'
import { saveRemovedProjectAnswer } from '@/api/projects'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent } from '@/components/ui/dialog'
import { ConfirmPanel } from '../confirm-panel'
import { ErrorLine } from '../error-line'
import { forgetEdits } from '../kept-edits'
import { forgetProject } from '../kept-words'
import { useMessages } from '@/i18n'
import { projectSettingsMessages } from './messages'

export function RemoveProject({ project }: { project: Project }) {
  const t = useMessages(projectSettingsMessages)
  const talks = useQuery(threadsQuery(project.id))
  const threads = talks.data
  const [open, setOpen] = useState(false)
  // The removal last sent and not answered. Kept here, not in the dialog,
  // which unmounts when closed: reopening after a lost answer is a retry of
  // the same command, and replays it.
  const pending = useRef<Attempt | null>(null)
  const attempt = () => (pending.current = attemptFor(pending.current, { remove: project.id }))
  const settled = () => {
    pending.current = null
  }
  const count = threads?.length

  return (
    <section className="space-y-3 rounded-md border border-destructive-border p-4">
      <div className="flex items-start justify-between gap-4">
        <div className="space-y-1">
          <h2 className="text-sm font-medium text-destructive-foreground">{t('removeProject')}</h2>
          <p className="text-xs text-muted-foreground">
            {count !== undefined && count > 0
              ? t(count === 1 ? 'hasOne' : count === 2 ? 'hasTwo' : count % 100 >= 3 && count % 100 <= 10 ? 'hasFew' : 'hasMany', { count })
              : t('removeHint')}
          </p>
          {/* Why Remove stays off while the conversations are not known. */}
          {talks.error !== null && <ErrorLine error={talks.error} onRetry={() => void talks.refetch()} />}
        </div>
        <Button
          size="sm"
          variant="destructive"
          onClick={() => setOpen(true)}
          // Off until the conversations are known, and while there are any.
          disabled={count !== 0}
        >
          <Trash2 />
          {t('remove')}
        </Button>
      </div>
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent>
          {/* The popup unmounts when closed: its error line starts afresh. */}
          <ConfirmRemove project={project} attempt={attempt} settled={settled} />
        </DialogContent>
      </Dialog>
    </section>
  )
}

function ConfirmRemove({
  project,
  attempt,
  settled,
}: {
  project: Project
  /** The command to send: the unanswered one again, or a new one. */
  attempt: () => Attempt
  /** The removal succeeded: the next is a new command. */
  settled: () => void
}) {
  const queryClient = useQueryClient()
  const t = useMessages(projectSettingsMessages)
  const navigate = useNavigate()

  const remove = useMutation({
    mutationFn: (commandId: string) => removeProject(project.id, commandId),
    onSuccess: async () => {
      settled()
      // Home first, so nothing on screen asks after the project any more.
      await navigate({ to: '/' })
      forgetProject(project.id)
      forgetEdits(project.id)
      await saveRemovedProjectAnswer(queryClient, project.id)
      void queryClient.invalidateQueries({ queryKey: projectsQuery.queryKey })
    },
    // A conversation started since: the zone learns it and turns Remove off.
    onError: () =>
      void queryClient.invalidateQueries({ queryKey: threadsQuery(project.id).queryKey }),
  })

  const confirm = () => {
    remove.mutate(attempt().commandId)
  }

  return (
    <ConfirmPanel
      question={<>{t('removeQuestionBefore')}<span dir="auto">{project.name}</span>{t('removeQuestionAfter')}</>}
      description={<>
        {t('removeDescBefore')}<code className="font-mono" dir="ltr">{project.slug}</code>{t('removeDescAfter')}
      </>}
      error={remove.error} confirmLabel={t('removeProject')} pending={remove.isPending} pendingLabel={t('removing')}
      onConfirm={confirm} presentation={{ kind: 'dialog', className: 'grid gap-4' }}
    />
  )
}
