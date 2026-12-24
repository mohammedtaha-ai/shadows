// One job: the plan page's project recheck, a button, the line about the newest batch, and the
// "Rechecking…" state while Core still counts rows unfinished.

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { type LastRecheck, invalidateRuns, lastRecheckQuery, recheckProject } from '@/api/runs'
import { Terminal } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { workflowsMessages } from './messages'

const clock = new Intl.DateTimeFormat(undefined, { hour: '2-digit', minute: '2-digit', hour12: false })

function timeOf(recheck: LastRecheck): string {
  const at = new Date(recheck.finished_at ?? recheck.created_at)
  return Number.isNaN(at.getTime()) ? '' : clock.format(at)
}

/** The line between the progress bar and the buttons; nothing when the project had no recheck. */
export function RecheckLine({ workflowId, open = false, onToggle }: {
  workflowId: string; open?: boolean; onToggle?: () => void
}) {
  const t = useMessages(workflowsMessages)
  const { data } = useQuery(lastRecheckQuery(workflowId))
  if (data == null) return null
  const { passed, failed, not_run: notRun } = data.counts
  return <p className="flex items-center gap-1.5 text-xs tabular-nums text-muted-foreground">
    <span>
      {t('recheckLast', { time: timeOf(data), passed })}
      {failed > 0 && <> · <span className="text-destructive">{t('recheckFailed', { failed })}</span></>}
      {' '}{t('recheckNotRun', { notRun })}
    </span>
    {onToggle !== undefined && <Button variant="ghost" size="icon-xs" aria-pressed={open}
      aria-label={open ? t('recheckClose') : t('recheckOpen')} onClick={onToggle}>
      <Terminal aria-hidden className="size-3.5" />
    </Button>}
  </p>
}

/** "Recheck project", or "Rechecking…" in its place while a batch has unfinished rows. */
export function RecheckControl({ workflowId, onStarted }: { workflowId: string; onStarted?: () => void }) {
  const t = useMessages(workflowsMessages)
  const queryClient = useQueryClient()
  const { data } = useQuery(lastRecheckQuery(workflowId))
  const recheck = useMutation({
    mutationFn: (commandId: string) => recheckProject(workflowId, commandId),
    onSuccess: () => { onStarted?.() },
    onSettled: () => { invalidateRuns(queryClient) },
  })
  if (data != null && data.counts.unfinished > 0) {
    const { passed, failed, timed_out, inconclusive, not_run, unfinished } = data.counts
    const total = passed + failed + timed_out + inconclusive + not_run + unfinished
    return <span role="status" className="px-2 text-xs tabular-nums text-muted-foreground">
      {t('rechecking', { done: total - unfinished, total })}
    </span>
  }
  return <>
    <Button variant="outline" size="sm" disabled={recheck.isPending}
      className="text-xs shadow-2xs transition-all hover:bg-accent/40"
      onClick={() => { recheck.reset(); recheck.mutate(crypto.randomUUID()) }}>
      {t('recheckProject')}
    </Button>
    {recheck.error !== null && <ErrorLine error={recheck.error} />}
  </>
}
