// One job: the plan page's terminal panel for the project's newest recheck batch: its checks on the
// left, the selected check's output on the right, live while the batch runs.

import { taskLabel } from '@/api/task-label'
import { useQuery } from '@tanstack/react-query'
import { cn } from 'cn'
import { Check, ChevronDown, CircleDashed, CircleOff, CircleQuestionMark, Loader, type LucideIcon, Minus, Timer, X } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { type CheckOutcome, type LastRecheck, type RecheckRow, lastRecheckQuery, recheckRowsQuery } from '@/api/runs'
import { Button } from '@/components/ui/button'
import { rowKey, useRecheckOutput } from '@/stream'
import { useMessages } from '@/i18n'
import { useMoment } from '../moment'
import { ReadLine } from '../read-line'
import { workflowsMessages } from './messages'
import { RecheckCounts } from './recheck-counts'

/** `no_test`: its command ended well and tested nothing, which is not a pass. */
type RowState = CheckOutcome | 'no_test' | 'running' | 'waiting'

/** `told` shows the word beside the icon: a check that did not pass is not left to its icon. */
const ROWS = {
  passed: { icon: Check, words: 'rowPassed', tone: 'text-success', told: false },
  failed: { icon: X, words: 'rowFailed', tone: 'text-destructive', told: true },
  timed_out: { icon: Timer, words: 'rowTimedOut', tone: 'text-warning', told: true },
  inconclusive: { icon: CircleQuestionMark, words: 'rowInconclusive', tone: 'text-warning', told: true },
  not_run: { icon: Minus, words: 'rowNotRun', tone: 'text-muted-foreground', told: true },
  no_test: { icon: CircleOff, words: 'rowNoTest', tone: 'text-warning', told: true },
  running: { icon: Loader, words: 'rowRunning', tone: 'text-accent-line', told: false },
  waiting: { icon: CircleDashed, words: 'rowWaiting', tone: 'text-faint-foreground', told: false },
} as const satisfies Record<RowState, { icon: LucideIcon; words: string; tone: string; told: boolean }>

function stateOf(row: RecheckRow, live: string | null): RowState {
  if (row.outcome === 'passed' && row.proved_nothing === true) return 'no_test'
  return row.outcome ?? (row.started_at !== null || rowKey(row) === live ? 'running' : 'waiting')
}

function RowMark({ state }: { state: RowState }) {
  const t = useMessages(workflowsMessages)
  const { icon: Icon, words, tone, told } = ROWS[state]
  return <>
    <Icon aria-hidden className={cn('size-3.5 shrink-0', tone, state === 'running' && 'motion-safe:animate-spin')} />
    <span className={told ? cn('shrink-0', tone) : 'sr-only'}>{t(words)}</span>
  </>
}

/** The panel; nothing while the project has had no recheck. */
export function RecheckPanel({ workflowId, onClose }: { workflowId: string; onClose: () => void }) {
  const t = useMessages(workflowsMessages)
  const moment = useMoment()
  const whoBegan = (began: LastRecheck['began']): string => began.kind === 'person' ? t('beganPerson')
    : began.kind === 'planner' ? t('beganPlanner') : t('beganTask', { task: taskLabel(began.task), plan: began.plan_title })
  const { data: last } = useQuery(lastRecheckQuery(workflowId))
  const recheckId = last?.recheck_id
  const rows = useQuery({ ...recheckRowsQuery(recheckId ?? ''), enabled: recheckId !== undefined })
  const output = useRecheckOutput(recheckId, workflowId)
  const [picked, setPicked] = useState<{ recheck: string; key: string } | null>(null)
  const scroller = useRef<HTMLPreElement>(null)

  const list = rows.data ?? []
  const stored = list.find((row) => stateOf(row, null) === 'running')
  const running = output.running ?? (stored === undefined ? null : rowKey(stored))
  const chosen = picked !== null && picked.recheck === recheckId ? picked.key : null
  const selected = list.find((row) => rowKey(row) === (chosen ?? running)) ?? list[0]
  const key = selected === undefined ? null : rowKey(selected)
  // A finished row shows what Core stored; a running one, what has arrived.
  const text = selected === undefined || key === null ? '' : selected.output ?? output.text[key] ?? ''

  useEffect(() => {
    const element = scroller.current
    if (element !== null && key === running) element.scrollTop = element.scrollHeight
  }, [text, key, running])

  if (last == null) return null
  return (
    // At most 18rem, and it gives way to a short window: the graph above (no basis) reaches zero first, then
    // this shrinks, down to nothing, so the plan page never grows past the window.
    <section aria-label={t('recheckPanel')}
      className="flex h-72 min-h-0 flex-col overflow-hidden border-t border-border bg-background">
      <header className="flex items-center gap-3 border-b border-border px-4 py-1.5 text-xs">
        <h2 className="font-semibold">{t('recheckPanel')}</h2>
        <span className="text-muted-foreground">
          {t('recheckAt', { who: whoBegan(last.began), time: moment(last.created_at) })}
        </span>
        <span className="ms-auto tabular-nums text-muted-foreground"><RecheckCounts counts={last.counts} /></span>
        <Button variant="ghost" size="icon-sm" aria-label={t('recheckClosePanel')} onClick={onClose}>
          <ChevronDown aria-hidden className="size-4" />
        </Button>
      </header>
      <div className="px-4 py-1 empty:hidden">
        <ReadLine read={rows} reading={t('recheckRowsReading')} unread={t('recheckRowsUnread')} />
      </div>
      <div className="flex min-h-0 flex-1">
        {/* `relative`: each row's screen-reader state is absolutely placed, and without a positioned list its
            box escapes this scroller to the page's `main`, which then overflows the window. */}
        <ul aria-label={t('recheckChecks')} className="relative w-72 shrink-0 overflow-y-auto border-e border-border py-1">
          {list.map((row) => {
            const state = stateOf(row, output.running)
            const rowId = rowKey(row)
            return (
              <li key={rowId}>
                <button type="button" aria-pressed={rowId === key} title={row.command}
                  onClick={() => { if (recheckId !== undefined) setPicked({ recheck: recheckId, key: rowId }) }}
                  className={cn('flex w-full items-center gap-2 px-3 py-1 text-start text-xs hover:bg-accent/40',
                    rowId === key && 'bg-accent/60')}>
                  <RowMark state={state} />
                  <span className="shrink-0 font-mono text-2xs text-muted-foreground">{taskLabel(row.task)}</span>
                  <span className="truncate font-mono">{row.command === '' ? row.check_id : row.command}</span>
                </button>
              </li>
            )
          })}
        </ul>
        <pre ref={scroller} aria-label={t('recheckOutput')} dir="ltr" tabIndex={0}
          className="min-w-0 flex-1 overflow-auto whitespace-pre-wrap break-words bg-muted/30 p-3 font-mono text-xs">
          {text}
          {selected?.truncated === true && `\n${t('outputCut')}`}
          {output.lagged && `\n${t('outputMissed')}`}
        </pre>
      </div>
    </section>
  )
}
