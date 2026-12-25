// One job: rejecting a work, and the works that cannot come in without it.

import { useQueryClient } from '@tanstack/react-query'
import type { RefObject } from 'react'
import { invalidateWorks, rejectWork, type Work, workRefusal } from '@/api/works'
import { useMessages } from '@/i18n'
import { actionMessages } from './action-messages'
import { DecisionDialog } from './decision-dialog'
import { heldMessages } from './held-messages'
import { NameList } from './name-list'
import { Refusal } from './refusal'
import { useWorkCommand } from './use-work-command'
import { NamedWork } from './work-name'

export function RejectDialog({ work, open, home, onClose }: {
  work: Work
  open: boolean
  home: RefObject<HTMLElement | null>
  onClose: () => void
}) {
  const t = useMessages(actionMessages)
  const words = useMessages(heldMessages)
  const client = useQueryClient()
  const reject = useWorkCommand(
    ({ all }: { all: boolean }, commandId) => rejectWork(work.id, commandId, all),
    async () => {
      onClose()
      await invalidateWorks(client)
    },
  )
  // Core names what is built on it; only then are those asked for too.
  const refusal = workRefusal(reject.error)
  const above = refusal?.code === 'stood_on' ? refusal.works : []
  const with_ = above.length > 0
  return (
    <DecisionDialog open={open} title={t('rejectTitle')} about={t('rejectAbout')} home={home} danger
      confirm={t(with_ ? 'rejectAll' : 'rejectNow')} confirming={t('rejecting')} pending={reject.pending}
      onConfirm={() => reject.press({ all: with_ })} onClose={() => { if (!reject.inDoubt) reject.forget(); onClose() }}>
      {work.state === 'open' && <p>{t('rejectStops')}</p>}
      {with_ ? <div role="alert" className="space-y-1.5">
        <p>{t('rejectWith')}</p>
        <NameList label={words('worksLabel')} names={above.map(id => ({ key: id, name: <NamedWork projectId={work.project_id} id={id} /> }))} />
      </div> : <Refusal projectId={work.project_id} prefix={work.prefix} error={reject.error} />}
    </DecisionDialog>
  )
}
