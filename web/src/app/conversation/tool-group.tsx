// One job: a run of tool calls drawn as one line that opens into a framed list of
// rows, each opening alone to its command and result; a lone call is its own row,
// and inside a turn box the run is the framed rows alone.

import { cn } from 'cn'
import { useLocation } from '@tanstack/react-router'
import { useQuery } from '@tanstack/react-query'
import { Ban, CheckCircle2, ChevronRight, LoaderCircle, Terminal, X } from 'lucide-react'
import { memo, useEffect, useMemo, useState } from 'react'
import { attemptToolCallQuery } from '@/api/runs'
import { threadToolCallQuery } from '@/api/threads'
import { useLocale, useMessages } from '@/i18n'
import { OpenFileButton, TextWithPaths } from '../file-path'
import { firstChange } from '../first-change'
import { type ActivityKey, activityMessages } from './activity-messages'
import { type ToolStep, allWait, stepOpen } from './activity-rows'
import { groupSummary, stepLine } from './activity-text'
import { MessageActions } from './message-actions'
import { duration } from './subagent-text'
import { ToolDiff } from './tool-diff'
import type { Say as SayOf } from './say'
import { StepWaits } from './step-waits'
import { useDetailShown, useOpenChoice } from './transcript-window'

type Say = SayOf<ActivityKey>

const running = (step: ToolStep) => stepOpen(step) && step.waits !== true

/** The clock, ticking once a second while `active`. */
function useElapsed(active: boolean): number {
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    if (!active) return
    const timer = setInterval(() => setNow(Date.now()), 1000)
    return () => clearInterval(timer)
  }, [active])
  return now
}

const at = (time: string | null) => {
  if (time === null) return null
  const ms = Date.parse(time)
  return Number.isNaN(ms) ? null : ms
}

/** How long a step took, or has taken; `null` without times. */
function stepTime(step: ToolStep, now: number, say: Say): string | null {
  const start = at(step.startedAt)
  // Until the person allows it there is no work whose time could be counted.
  if (start === null || step.waits === true) return null
  if (running(step)) return duration(Math.max(0, now - start), say)
  const end = at(step.finishedAt)
  return end === null ? null : duration(Math.max(0, end - start), say)
}

function groupTime(steps: readonly ToolStep[], busy: boolean, now: number, say: Say): string | null {
  const first = at(steps[0]?.startedAt ?? null)
  if (first === null) return null
  if (busy) return duration(Math.max(0, now - first), say)
  const last = at(steps.at(-1)?.finishedAt ?? null)
  return last === null ? null : duration(Math.max(0, last - first), say)
}

const CLAMPED_LINES = 6
const CLAMPED_CHARS = 600

/** A failed step's error as Core sent it, shortened to six lines past that. */
function ErrorText({ text, indent }: { text: string; indent: string }) {
  const say = useMessages(activityMessages)
  const long = text.split('\n').length > CLAMPED_LINES || text.length > CLAMPED_CHARS
  const [all, setAll] = useState(false)
  return (
    <div className={cn('mt-1.5', indent)}>
      <pre
        dir="auto"
        className={cn(
          'rounded-lg border border-destructive-border/60 bg-destructive/10 px-3 py-2 font-mono text-xs break-words whitespace-pre-wrap text-destructive-foreground',
          long && !all && 'line-clamp-6',
        )}
      >
        {text}
      </pre>
      {long && (
        <button
          type="button"
          onClick={() => setAll(!all)}
          className="mt-1 text-xs font-medium text-accent-line underline underline-offset-2"
        >
          {all ? say('showLess') : say('showAll')}
        </button>
      )}
    </div>
  )
}

function StatusMark({ step }: { step: ToolStep }) {
  const say = useMessages(activityMessages)
  if (step.waits === true) return <StepWaits />
  if (running(step)) {
    return (
      <LoaderCircle
        aria-label={say('running')}
        className="mt-px size-3.5 shrink-0 animate-spin text-accent-line motion-reduce:animate-none"
      />
    )
  }
  if (step.status === 'failed') {
    return <X aria-label={say('failed')} className="mt-px size-3.5 shrink-0 text-destructive" />
  }
  if (step.status === 'stopped') {
    return <Ban aria-label={say('stopped')} className="mt-px size-3.5 shrink-0 text-faint-foreground" />
  }
  return <CheckCircle2 aria-hidden className="mt-px size-3.5 shrink-0 text-success/90" />
}

/** Where a call's input and output are read from: its thread or its attempt. */
export type ToolSource = { kind: 'thread' | 'attempt'; id: string }

const CODE =
  'max-h-60 overflow-auto rounded-md bg-muted/40 p-3 font-mono text-xs break-words whitespace-pre-wrap'

/** One call's command and its output, read when the row opens. */
function ToolDetail({ source, call, indent }: { source: ToolSource; call: string; indent: string }) {
  const say = useMessages(activityMessages)
  const detail = useQuery(
    source.kind === 'thread' ? threadToolCallQuery(source.id, call) : attemptToolCallQuery(source.id, call),
  )
  const body = (() => {
    if (detail.isPending) {
      return (
        <div role="status" aria-label={say('loadingDetails')} className="space-y-2">
          <div className="h-10 animate-pulse rounded-md bg-muted/50 motion-reduce:animate-none" />
          <div className="h-16 animate-pulse rounded-md bg-muted/40 motion-reduce:animate-none" />
        </div>
      )
    }
    if (detail.isError) return <p className="text-xs text-destructive">{say('detailsError')}</p>
    const read = detail.data
    if (!read.available) {
      return <p className="text-xs text-muted-foreground">{say('detailsGone')}</p>
    }
    return (
      <>
        {read.input !== null && (
          <div>
            <pre aria-label={say('command')} dir="ltr" className={CODE}>{read.input}</pre>
            {read.input_truncated && <p className="mt-1 text-xs text-warning">{say('commandCut')}</p>}
          </div>
        )}
        {read.output === null ? (
          <p className="text-xs text-muted-foreground">{say('noTextOutput')}</p>
        ) : (
          <div>
            <pre aria-label={say('output')} dir="ltr" className={cn(CODE, 'max-h-80')}>
              {read.output ? <TextWithPaths text={read.output} /> : say('emptyOutput')}
            </pre>
            {read.output_truncated && <p className="mt-1 text-xs text-warning">{say('outputCut')}</p>}
          </div>
        )}
      </>
    )
  })()
  return <div className={cn('mt-2 space-y-2', indent)}>{body}</div>
}

function StepLine({
  step,
  now,
  source,
}: {
  step: ToolStep
  now: number
  source: ToolSource | undefined
}) {
  const say = useMessages(activityMessages)
  const { locale } = useLocale()
  const line = stepLine(step, say, locale === 'ar')
  const time = stepTime(step, now, say)
  // The reader's choice outlives this row: it is kept under the step's own key.
  const [shown, setShown] = useDetailShown(step.key)
  const drawable =
    step.kind === 'edit' &&
    ((step.diff?.length ?? 0) > 0 || step.added !== null || step.removed !== null)
  const isBusy = stepOpen(step)
  // A live call has no transcript entry until it ends.
  const readable = source !== undefined && step.callId !== null && !isBusy
  const openable = drawable || readable
  const head = (
    <>
      {openable ? (
        <ChevronRight
          className={cn('size-3.5 shrink-0 text-accent-line transition-transform', shown ? 'rotate-90' : 'rtl:-scale-x-100')}
        />
      ) : (
        <span aria-hidden className="size-3.5 shrink-0" />
      )}
      <StatusMark step={step} />
      {/* One line, cut with an ellipsis: the full text is the hover title and, opened, the code block. */}
      <span dir="auto" title={line.text} className="min-w-0 truncate text-foreground/90">
        {line.text}
      </span>
      {line.counts !== null && (
        <span dir="ltr" className="shrink-0 rounded-md border border-accent-line/30 bg-accent-softer/90 px-1.5 py-0.5 font-mono text-2xs font-medium text-accent-line tabular-nums">
          {line.counts}
        </span>
      )}
      {step.status === 'failed' && <span className="shrink-0 font-medium text-destructive">{say('failedLower')}</span>}
      {step.waits === true && <span aria-hidden className="ms-auto shrink-0 ps-2 font-medium text-warning">{say('statusWaiting')}</span>}
      {time !== null && (
        <span className="ms-auto shrink-0 ps-2 font-mono text-2xs text-faint-foreground tabular-nums">
          {time}
        </span>
      )}
    </>
  )
  const headClass = 'flex w-full min-w-0 items-center gap-2 text-start text-xs text-muted-foreground'
  return (
    <div
      id={step.ordinal === null ? undefined : `entry-${step.ordinal}`}
      className={cn(
        'px-3 py-1.5 transition-colors',
        step.waits === true ? 'bg-warning/10' : isBusy ? 'bg-accent/15' : openable && 'hover:bg-muted/40',
      )}
    >
      <div className="flex items-center gap-1">
        {openable ? (
          <button
            type="button"
            aria-expanded={shown}
            aria-label={drawable ? say('showDiff') : say(shown ? 'hideDetails' : 'showDetails', { text: line.text })}
            onClick={() => setShown(!shown)}
            className={cn(headClass, 'cursor-pointer')}
          >
            {head}
          </button>
        ) : (
          <p className={headClass}>{head}</p>
        )}
        {/* Only these two kinds name a file as their target. */}
        {(step.kind === 'read' || step.kind === 'edit') && step.target !== null && (
          <OpenFileButton path={step.target} line={firstChange(step.diff) ?? step.lines?.[0]} className="-my-1" />
        )}
      </div>
      {step.status === 'failed' && step.error !== null && step.error !== '' && (
        <ErrorText text={step.error} indent="ps-[22px]" />
      )}
      {shown && drawable && <ToolDiff diff={step.diff} />}
      {shown && !drawable && readable && step.callId !== null && (
        <ToolDetail source={source} call={step.callId} indent="ps-[22px]" />
      )}
    </div>
  )
}

/** What Copy puts on the clipboard: each step's line, one per line. */
const copyOf = (steps: readonly ToolStep[], say: Say) => steps.map((step) => stepLine(step, say).text).join('\n')

export const ToolGroup = memo(function ToolGroup({
  steps,
  ordinals,
  forkProjectId,
  forkThreadId,
  forkEntryId,
  source,
  inTurn = false,
  copy,
}: {
  steps: readonly ToolStep[]
  /** The members' ordinals joined: a stable key for a link and for memo. */
  ordinals: string
  forkProjectId?: string
  forkThreadId?: string
  forkEntryId?: string
  /** Where an ended call's input and output are read; none, and its rows do not open for them. */
  source?: ToolSource
  /** Inside a turn box, whose header already opens and sums the run: the rows alone. */
  inTurn?: boolean
  /** The steps Copy puts on the clipboard when this holds only a part of a run; `null`: no actions here. */
  copy?: readonly ToolStep[] | null
}) {
  const say = useMessages(activityMessages)
  const busy = steps.some(stepOpen)
  const waits = allWait(steps)
  const now = useElapsed(steps.some(running))
  // Chosen by the reader, kept under the steps' keys: a prepend that moves the first step keeps it.
  const [open, choose] = useOpenChoice(useMemo(() => steps.map((step) => step.key), [steps]), busy)
  const hash = useLocation().hash.replace(/^#/, '')

  // A link to a member's entry opens its group and lands on that step.
  const linked = ordinals.split(',').some((ordinal) => hash === `entry-${ordinal}`)
  useEffect(() => { if (linked) choose(true) }, [linked, choose])
  useEffect(() => {
    if (!linked || steps.length < 2) return
    const frame = requestAnimationFrame(() =>
      document.getElementById(hash)?.scrollIntoView({ block: 'center' }),
    )
    return () => cancelAnimationFrame(frame)
  }, [linked, hash, steps.length])

  const forkPoint =
    forkProjectId === undefined || forkThreadId === undefined || forkEntryId === undefined
      ? undefined
      : { projectId: forkProjectId, threadId: forkThreadId, entryId: forkEntryId }

  const only = steps.length === 1 ? steps[0] : undefined
  const failed = steps.filter((step) => step.status === 'failed').length
  const time = waits ? null : groupTime(steps, busy, now, say)

  const rows = (
    <ol className="divide-y divide-border/60 overflow-hidden rounded-lg border border-border/60">
      {steps.map((step) => (
        <li key={step.key}>
          <StepLine step={step} now={now} source={source} />
        </li>
      ))}
    </ol>
  )

  return (
    <>
      {inTurn ? (
        rows
      ) : only !== undefined ? (
        <div
          id={only.ordinal === null ? undefined : `entry-${only.ordinal}`}
          className="surface-panel rounded-xl px-3 py-2"
        >
          <StepLine step={{ ...only, ordinal: null }} now={now} source={source} />
        </div>
      ) : (
        <div className="surface-panel rounded-xl p-3">
          <button
            type="button"
            aria-expanded={open}
            onClick={() => choose(!open)}
            className="flex w-full items-center gap-2.5 text-start text-xs font-medium text-secondary-foreground transition-colors hover:text-foreground"
          >
            <ChevronRight
              className={cn(
                'size-4 shrink-0 text-accent-line transition-transform duration-150',
                open ? 'rotate-90' : 'rtl:-scale-x-100',
              )}
            />
            {waits ? <StepWaits /> : busy ? (
              <LoaderCircle
                aria-label={say('running')}
                className="size-3.5 shrink-0 animate-spin text-accent-line motion-reduce:animate-none"
              />
            ) : (
              <Terminal aria-hidden className="size-3.5 shrink-0 text-accent-line/85" />
            )}
            <span dir="auto" className="font-medium text-foreground">
              {groupSummary(steps, say)}
            </span>
            {failed > 0 && <span className="font-medium text-destructive">{say('failedCount', { n: failed })}</span>}
            {waits && <span aria-hidden className="ms-auto font-medium text-warning">{say('statusWaiting')}</span>}
            {time !== null && (
              <span className="ms-auto rounded-full border border-border/70 bg-background/60 px-2 py-0.5 font-mono text-2xs text-muted-foreground tabular-nums">
                {time}
              </span>
            )}
          </button>
          {open && <div className="mt-2.5">{rows}</div>}
        </div>
      )}
      {!busy && copy !== null && (
        <div>
          <MessageActions text={copyOf(copy ?? steps, say)} forkPoint={forkPoint} />
        </div>
      )}
    </>
  )
})
