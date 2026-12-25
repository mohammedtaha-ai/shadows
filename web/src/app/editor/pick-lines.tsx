// One job: a difference whose lines a person can point at, one or several, to write something beneath them.
//
// Nothing of it shows until a line has the pointer or the keyboard, or was tapped. The whole difference is one stop of
// the Tab key; the arrows go from line to line.

import { cn } from 'cn'
import { MessageSquarePlus } from 'lucide-react'
import { type FocusEvent, type KeyboardEvent, memo, type MouseEvent, type PointerEvent, type ReactNode, useEffect, useEffectEvent, useId, useMemo, useRef, useState } from 'react'
import type { DiffHunk } from '@/api/threads'
import { type DrawnLine, type NumberedLine, numberedLines, ToolDiff } from '@/app/conversation'
import { useMessages } from '@/i18n'
import { spanOf } from './find-lines'
import { editorMessages } from './messages'

/** What is written beneath lines of a difference, and the way to write more. */
export interface LineNotes {
  /** Each stands beneath the line `to` of its hunk. */
  readonly notes: readonly { readonly id: string; readonly hunk: number; readonly to: number; readonly node: ReactNode }[]
  /** Left out where nothing can be written. */
  readonly begin?: ((lines: readonly NumberedLine[]) => void) | undefined
}

/** `from` is where the choice began, `to` the line under the hand: either may be the upper one. */
interface Picked { readonly hunk: number; readonly from: number; readonly to: number }

const reach = ({ from, to }: Picked): [number, number] => from < to ? [from, to] : [to, from]
const holds = (picked: Picked | null, hunk: number, at: number): picked is Picked => {
  if (picked === null || picked.hunk !== hunk) return false
  const [first, last] = reach(picked)
  return at >= first && at <= last
}

const isButton = (event: { target: EventTarget }) => (event.target as Element).closest('[data-line]') !== null
/** The text under a drawn mouse is not being marked. */
const hold = (event: MouseEvent) => { if (isButton(event)) event.preventDefault() }

/** The hunk and the place of the line under an event of the frame. */
function lineOf(event: { target: EventTarget }): [hunk: number, at: number] | undefined {
  const place = (event.target as Element).closest('[data-at]')?.getAttribute('data-at')?.split(':').map(Number)
  return place === undefined ? undefined : [place[0]!, place[1]!]
}

/** One line of what may be thousands: drawn again only when something of its own changed. */
const Line = memo(function Line({ id, hunk, at, op, className, cells, open, name, chosen, hand, stop }: Omit<DrawnLine, 'cells'> & {
  cells: ReactNode
  id: string
  /** A note can be begun on it. */
  open: boolean
  name: string
  chosen: boolean
  /** The hand is on it, last of the chosen. */
  hand: boolean
  stop: boolean
}) {
  return (
    <div data-diff={op} data-at={`${hunk}:${at}`} className={cn(className, open && 'group/line pointer-coarse:py-1.5', chosen && 'bg-accent-line/25')}>
      {open && <span className="sticky start-0 z-10 w-0 self-stretch">
        <button type="button" data-line={`${hunk}:${at}`} tabIndex={stop ? 0 : -1} aria-label={name} aria-describedby={`${id}-${hunk}-${at}`}
          className={cn('absolute -inset-y-0.5 -start-1 flex w-9 items-center justify-center rounded-md bg-primary text-primary-foreground opacity-0 outline-none group-hover/line:opacity-100 focus-visible:opacity-100 focus-visible:ring-2 focus-visible:ring-ring pointer-coarse:-inset-y-1.5',
            hand && 'opacity-100')}>
          <MessageSquarePlus aria-hidden className="size-3.5" />
        </button>
      </span>}
      <span id={`${id}-${hunk}-${at}`} className="contents">{cells}</span>
    </div>
  )
})

export function PickLines({ hunks, notes: { notes, begin } }: { hunks: readonly DiffHunk[]; notes: LineNotes }) {
  const t = useMessages(editorMessages)
  const id = useId()
  const frame = useRef<HTMLDivElement>(null)
  const [picked, setPicked] = useState<Picked | null>(null)
  /** Where the Tab key comes back to. */
  const [stop, setStop] = useState<readonly [hunk: number, at: number] | null>(null)
  /** Where a mouse went down, until it is let go. */
  const drawn = useRef<Picked | null>(null)
  const rows = useMemo(() => hunks.map(numberedLines), [hunks])

  const choose = (choice: Picked) => { setPicked(choice); setStop([choice.hunk, choice.to]) }
  const focus = (hunk: number, at: number) => frame.current?.querySelector<HTMLElement>(`[data-line="${hunk}:${at}"]`)?.focus()
  const start = (choice: Picked) => {
    const [first, last] = reach(choice)
    choose(choice)
    begin?.(rows[choice.hunk]!.slice(first, last + 1))
  }
  const letGo = useEffectEvent(() => {
    const choice = drawn.current
    drawn.current = null
    // On one line alone the press of its button does it.
    if (choice !== null && choice.from !== choice.to) start(choice)
  })
  useEffect(() => {
    const listener = () => letGo()
    window.addEventListener('pointerup', listener)
    return () => window.removeEventListener('pointerup', listener)
  }, [])

  const over = (event: PointerEvent) => {
    const from = drawn.current
    const line = lineOf(event)
    if (from === null || event.buttons !== 1 || line === undefined) return
    const [hunk, at] = line
    // Lines on both sides of a gap do not stand together.
    const to = hunk === from.hunk ? at : hunk < from.hunk ? 0 : rows[from.hunk]!.length - 1
    drawn.current = { ...from, to }
    choose(drawn.current)
  }
  const move = (event: KeyboardEvent) => {
    const line = isButton(event) ? lineOf(event) : undefined
    if (line === undefined) return
    const [hunk, at] = line
    const last = (of: number) => rows[of]!.length - 1
    let to: [number, number] | undefined
    if (event.key === 'ArrowDown') to = at < last(hunk) ? [hunk, at + 1] : hunk + 1 < rows.length ? [hunk + 1, 0] : undefined
    else if (event.key === 'ArrowUp') to = at > 0 ? [hunk, at - 1] : hunk > 0 ? [hunk - 1, last(hunk - 1)] : undefined
    else if (event.key === 'Home') to = [0, 0]
    else if (event.key === 'End') to = [rows.length - 1, last(rows.length - 1)]
    else if (event.key === 'Escape' && picked !== null && picked.from !== picked.to) to = [hunk, at]
    else return
    event.preventDefault()
    if (to === undefined || (event.shiftKey && to[0] !== hunk)) return
    const from = !event.shiftKey ? to[1] : holds(picked, hunk, at) ? picked.from : at
    choose({ hunk: to[0], from, to: to[1] })
    focus(...to)
  }
  const down = (event: PointerEvent) => {
    const line = isButton(event) ? lineOf(event) : undefined
    if (line === undefined || event.pointerType === 'touch' || event.button !== 0 || event.shiftKey) return
    drawn.current = { hunk: line[0], from: line[1], to: line[1] }
  }
  const press = (event: MouseEvent) => {
    const line = lineOf(event)
    if (line === undefined) return
    const [hunk, at] = line
    // The keyboard's press is for all that was chosen, a mouse's for the line it is on.
    if (isButton(event)) start(event.shiftKey && picked?.hunk === hunk ? { ...picked, to: at }
      : event.detail === 0 && holds(picked, hunk, at) ? picked : { hunk, from: at, to: at })
    // A tap, or a press on the text. Words being marked to copy are left alone.
    else if (window.getSelection()?.isCollapsed !== false) {
      choose({ hunk, from: at, to: at })
      focus(hunk, at)
    }
  }
  /** What was chosen shows while the hand is here. Another window in front is no reason to forget it. */
  const leave = (event: FocusEvent) => {
    const here = event.currentTarget
    if (!here.contains(event.relatedTarget) && !here.contains(document.activeElement)) setPicked(null)
  }
  const nameOf = (hunk: number, at: number) => {
    const [first, last] = holds(picked, hunk, at) ? reach(picked) : [at, at]
    const { out, from, to } = spanOf(rows[hunk]!.slice(first, last + 1))
    return t(out ? 'noteOut' : from === to ? 'noteLine' : 'noteLines', { n: from, from, to })
  }

  const [stopHunk, stopAt] = stop !== null && stop[1] < (rows[stop[0]]?.length ?? 0) ? stop : [rows.findIndex(lines => lines.length > 0), 0]
  return (
    <div ref={frame} role="group" aria-label={t('lines')} aria-describedby={begin === undefined ? undefined : `${id}-keys`} className="group/lines" onBlur={leave}
      {...begin !== undefined && { onPointerOver: over, onPointerDown: down, onKeyDown: move, onClick: press, onMouseDown: hold }}>
      <ToolDiff diff={hunks} row={line => {
        const { hunk, at } = line
        const chosen = begin !== undefined && holds(picked, hunk, at)
        const beneath = notes.filter(note => note.hunk === hunk && note.to === at)
        return <>
          <Line {...line} id={id} open={begin !== undefined} name={begin === undefined ? '' : nameOf(hunk, at)}
            chosen={chosen} hand={chosen && picked?.to === at} stop={hunk === stopHunk && at === stopAt} />
          {beneath.length > 0 && <div className="sticky start-0 w-[100cqw] font-sans text-sm whitespace-normal">
            {beneath.map(note => <div key={note.id}>{note.node}</div>)}
          </div>}
        </>
      }} />
      {begin !== undefined && <p id={`${id}-keys`} className="sticky bottom-0 z-10 hidden bg-background/90 px-1 py-1.5 text-xs text-muted-foreground group-has-[[data-line]:focus-visible]/lines:block">{t('lineKeys')}</p>}
    </div>
  )
}
