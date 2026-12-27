/* eslint-disable react/only-export-components -- The open state is read by the box and by the header of a large box that is drawn as several rows. */
// One job: one run of a Planner turn's notices and tool calls as a collapsible
// box with a one-line summary; open while the run is live, folded once it ends.

import { formatList, tr } from '@/i18n'
import { cn } from 'cn'
import { useLocation } from '@tanstack/react-router'
import { ChevronRight, LoaderCircle, Terminal } from 'lucide-react'
import { type ReactNode, useEffect } from 'react'
import { useOpenChoice } from './transcript-window'
import { noticeName } from './notice-item'
import type { BoxNotice, TurnSummary } from './turn-blocks'

/** Shadows' notices carry no attempt card, so they are named by their sender. */
const senderName = (notice: BoxNotice) => (notice.sender === 'Shadows' ? 'Shadows' : noticeName(notice.card))

/** "Received a notice from Executor (sonnet), ran 5 tools": the parts that apply. */
function summaryLine(summary: TurnSummary): string {
  const parts = [
    ...(summary.notices.length === 0
      ? []
      : [tr('conversation.receivedNotice', { sender: formatList(summary.notices.map(senderName)) })]),
    ...(summary.tools === 0 ? [] : [tr('conversation.ranTools', { count: summary.tools })]),
  ]
  const line = parts.join(tr('common.listSeparator'))
  return line.charAt(0).toUpperCase() + line.slice(1)
}

/** The box's header: its summary and the button that opens the run. */
export function TurnHead({ summary, live, open, onToggle }: {
  summary: TurnSummary
  live: boolean
  open: boolean
  onToggle: () => void
}) {
  return (
    <button
      type="button"
      aria-expanded={open}
      onClick={onToggle}
      className="flex w-full items-center gap-2.5 text-start text-xs font-medium text-secondary-foreground transition-colors hover:text-foreground"
    >
      <ChevronRight
        className={cn('size-4 shrink-0 text-accent-line transition-transform duration-150', open && 'rotate-90')}
      />
      {live ? (
        <LoaderCircle
          aria-label={tr('conversation.running')}
          className="size-3.5 shrink-0 animate-spin text-accent-line motion-reduce:animate-none"
        />
      ) : (
        <Terminal aria-hidden className="size-3.5 shrink-0 text-accent-line/85" />
      )}
      <span dir="auto" className="font-medium text-foreground">{summaryLine(summary)}</span>
    </button>
  )
}

/** Whether a box is open: the reader's choice, else open while it runs. A link to one of its
 * ordinals opens it. Kept in the thread's transcript state under `keys` when there is one. */
export function useBoxOpen(keys: readonly string[], live: boolean, ordinals: readonly number[]): [boolean, () => void] {
  const [open, choose] = useOpenChoice(keys, live)
  const hash = useLocation().hash.replace(/^#/, '')
  const linked = ordinals.some((ordinal) => hash === `entry-${ordinal}`)
  useEffect(() => { if (linked) choose(true) }, [linked, choose])
  return [open, () => choose(!open)]
}

export function TurnBox({
  summary,
  live,
  ordinals,
  stateKeys = [],
  children,
}: {
  summary: TurnSummary
  /** The turn is still running and this is its last box. */
  live: boolean
  /** Every ordinal inside: a link to one opens the box. */
  ordinals: readonly number[]
  /** The rows' keys, under which the reader's choice is kept. */
  stateKeys?: readonly string[]
  children: ReactNode
}) {
  const [open, toggle] = useBoxOpen(stateKeys, live, ordinals)
  return (
    <div className="surface-panel rounded-xl p-3">
      <TurnHead summary={summary} live={live} open={open} onToggle={toggle} />
      {open && <ol className="mt-2.5 flex flex-col gap-4 border-t border-border/60 pt-2.5">{children}</ol>}
    </div>
  )
}
