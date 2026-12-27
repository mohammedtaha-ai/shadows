// One job: deleting a work's own copy, with what would be lost for good said first.

import { useQuery, useQueryClient } from '@tanstack/react-query'
import { type RefObject, useState } from 'react'
import { type Deleted, deleteWork, invalidateWorks, type Work, workChangesQuery, workRefusal } from '@/api/works'
import { useMessages } from '@/i18n'
import { writeWords, workPlace } from '../kept-words'
import { ReadLine } from '../read-line'
import { actionMessages } from './action-messages'
import { DecisionDialog } from './decision-dialog'
import { heldMessages } from './held-messages'
import { PathList } from './name-list'
import { Refusal } from './refusal'
import { useWorkCommand } from './use-work-command'

export function RemoveDialog({ work, open, home, onDone, onClose }: {
  work: Work
  open: boolean
  home: RefObject<HTMLElement | null>
  onDone: (deleted: Deleted) => void
  onClose: () => void
}) {
  const t = useMessages(actionMessages)
  const words = useMessages(heldMessages)
  const client = useQueryClient()
  const changes = useQuery({ ...workChangesQuery(work.id, false), enabled: open })
  // Agreed to for exactly these files: others found since ask again.
  const [agreed, setAgreed] = useState<string | null>(null)
  const lost = changes.data?.not_kept
  const about = changes.data?.loss_review ?? undefined
  const remove = useWorkCommand(
    ({ review }: { review: string | undefined }, commandId) => deleteWork(work.id, commandId, review),
    async deleted => {
      writeWords(workPlace(work.id), { text: '' })
      onDone(deleted)
      await invalidateWorks(client)
    },
    error => { if (workRefusal(error) !== null) void invalidateWorks(client) },
  )
  // An older reading may miss a file made since, so only a fresh one is enough to delete by.
  const known = lost !== undefined && changes.error === null && !changes.isFetching
  return (
    <DecisionDialog open={open} title={t('removeTitle')} about={t(work.applied_commit === null ? 'removeAbout' : 'removeAboutApplied')} home={home} danger
      confirm={t('removeNow')} confirming={t('removing')} pending={remove.pending}
      blocked={!known || (lost.length > 0 && (!about || agreed !== about))}
      onConfirm={() => {
        if (known && (!lost.length || (about && agreed === about))) {
          remove.press({ review: lost.length ? about : undefined })
        }
      }} onClose={() => { setAgreed(null); onClose() }}>
      <ReadLine read={changes} reading={t('readingLoss')} unread={t('lossUnread')} />
      {lost !== undefined && (lost.length === 0 ? <p>{t('losesNothing')}</p> : <div className="space-y-2">
        <p className="font-medium text-warning">{t('loses')}</p>
        <PathList label={words('filesLabel')} prefix={work.prefix} paths={lost} />
        <label className="flex items-center gap-2">
          <input type="checkbox" disabled={!about} checked={!!about && agreed === about} onChange={event => setAgreed(event.target.checked && about ? about : null)} />
          {t('agreeLoss')}
        </label>
      </div>)}
      {changes.data !== undefined && changes.data.uncommitted.length > 0 && <div className="space-y-1.5">
        <p>{t('keeps')}</p>
        <PathList label={words('filesLabel')} prefix={work.prefix} paths={changes.data.uncommitted} />
      </div>}
      <Refusal projectId={work.project_id} prefix={work.prefix} error={remove.error} />
    </DecisionDialog>
  )
}
