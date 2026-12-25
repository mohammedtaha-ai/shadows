// One job: who marked a task done, over what, and whether that still holds.

import { Link } from '@tanstack/react-router'
import { CircleAlert } from 'lucide-react'
import type { TaskRun } from '@/api/runs'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { DoneLine } from '../done-line'
import { proofMessages } from '../proof-messages'

export function DoneMark({ run, projectId, workflowId, busy, onKeep }: {
  run: TaskRun; projectId: string; workflowId: string; busy: boolean; onKeep: () => void
}) {
  const t = useMessages(proofMessages)
  const { no_longer_holds: broken } = run
  if (!run.done) return null
  return <>
    <DoneLine run={run} className="mt-2 block text-xs text-muted-foreground" />
    {broken && <section data-no-longer-holds className="mt-3 max-w-2xl space-y-1.5 rounded-xl border border-warning/40 bg-warning/10 px-4 py-3 text-xs">
      <p className="flex items-start gap-1.5 font-medium text-warning"><CircleAlert aria-hidden className="mt-px size-3.5 shrink-0" />{t('noLonger')}</p>
      <p className="text-muted-foreground">{t('noLongerMore')}</p>
      <div className="flex flex-wrap items-center gap-3">
        <Button size="sm" variant="outline" disabled={busy} onClick={onKeep}>{t('keepDone')}</Button>
        <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId }}
          className="rounded text-accent-line underline underline-offset-2 outline-none focus-visible:ring-2 focus-visible:ring-ring">{t('seeRecheck')}</Link>
      </div>
    </section>}
  </>
}
