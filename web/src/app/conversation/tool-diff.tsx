// One job: an edit's hunks drawn as lines with their old and new numbers.

import { cn } from 'cn'
import { Fragment, type ReactNode, useMemo } from 'react'
import type { DiffHunk } from '@/api/threads'
import { useMessages } from '@/i18n'
import { conversationMessages } from './conversation-messages'
import { type NumberedLine, numberedLines } from './numbered-lines'

const MARKS = { add: '+', remove: '−', context: ' ' } as const
const TINTS = {
  add: 'bg-success/15 text-foreground',
  remove: 'bg-destructive/15 text-foreground',
  context: 'text-foreground/85',
} as const

/** One line as this file draws it, for a page that puts something of its own on it. */
export interface DrawnLine {
  readonly hunk: number
  /** Its place in its hunk. */
  readonly at: number
  readonly op: NumberedLine['op']
  readonly className: string
  readonly cells: ReactNode
}

function drawLines(hunk: DiffHunk, index: number): DrawnLine[] {
  const counted = hunk.old_start != null || hunk.new_start != null
  return numberedLines(hunk).map(({ op, text, old, next }, at) => ({
    hunk: index, at, op, className: cn('flex whitespace-pre px-1.5 py-0.5', TINTS[op]),
    cells: <>
      {counted && (
        <>
          <span className="w-9 shrink-0 pe-1.5 text-end text-faint-foreground tabular-nums select-none">
            {old}
          </span>
          <span className="w-9 shrink-0 pe-1.5 text-end text-faint-foreground tabular-nums select-none">
            {next}
          </span>
        </>
      )}
      <span aria-hidden className="w-5 shrink-0 text-center font-bold select-none">
        {MARKS[op]}
      </span>
      <span>{text}</span>
    </>,
  }))
}

/** `diff` null with a count set is a diff Core left out for its size. `row` draws each line in place of the plain one,
 * and what it puts beneath a line may be as wide as the frame: `100cqw`. */
export function ToolDiff({ diff, row }: { diff: readonly DiffHunk[] | null; row?: (line: DrawnLine) => ReactNode }) {
  const t = useMessages(conversationMessages)
  // A long difference is drawn once, not at every key pressed over it.
  const drawn = useMemo(() => (diff ?? []).map(drawLines), [diff])
  if (diff === null || diff.length === 0) {
    return <p className="ps-6 text-xs text-muted-foreground">{t('diffTooLong')}</p>
  }
  const lines = diff.map((hunk, index) => {
    const before = diff[index - 1]
    return (
      <Fragment key={index}>
        {before !== undefined && before.path === hunk.path && (
          <div
            aria-label={t('gap')}
            className={cn('border-y border-border/40 bg-accent-softer/40 px-3 py-0.5 text-center text-muted-foreground', row !== undefined && 'sticky start-0 w-[100cqw]')}
          >
            ⋯
          </div>
        )}
        {before !== undefined && before.path !== hunk.path && (
          <div className="border-y border-border/70 bg-accent-softer px-3 py-1 font-semibold text-accent-line">
            {hunk.path}
          </div>
        )}
        {drawn[index]!.map(line => row === undefined ? <div key={line.at} data-diff={line.op} className={line.className}>{line.cells}</div>
          : <Fragment key={line.at}>{row(line)}</Fragment>)}
      </Fragment>
    )
  })
  return (
    <div
      dir="ltr"
      data-diff-frame
      className={cn('ms-6 mt-1.5 overflow-x-auto rounded-xl border border-accent-line/25 bg-background py-1 font-mono text-xs', row !== undefined && '@container')}
    >
      {row === undefined ? lines : <div className="w-max min-w-full">{lines}</div>}
    </div>
  )
}
