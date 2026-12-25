// One job: a plain text of code in a box with its line numbers.
//
// The numbers are text of the same size and line height as the box, so they stand beside their lines
// however long the file is; they follow the box as it scrolls. Tab indents, as in every code editor, so
// Escape lets go of it: the next Tab leaves the box, and a second Escape is the page's.

import { cn } from 'cn'
import { memo, useCallback, useId, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent } from 'react'
import { useMessages } from '@/i18n'
import { editorMessages } from './messages'

/** Numbers are drawn in blocks, so a new line draws the last block again and not all of them. */
const BLOCK = 500
/** Files of sentences rather than code: a line that starts in Arabic reads from the right. */
const SENTENCES = /\.(md|mdx|markdown|txt|rst|adoc)$/i

const Numbers = memo(function Numbers({ from, to }: { from: number; to: number }) {
  return <div>{Array.from({ length: to - from + 1 }, (_, index) => from + index).join('\n')}</div>
})

function countLines(text: string): number {
  let lines = 1
  for (let at = text.indexOf('\n'); at !== -1; at = text.indexOf('\n', at + 1)) lines += 1
  return lines
}

/** Where line `line` begins, counted from one; the last line's start past the end. */
function startOf(text: string, line: number): number {
  let at = 0
  for (let n = 1; n < line; n += 1) {
    const end = text.indexOf('\n', at)
    if (end === -1) break
    at = end + 1
  }
  return at
}

/** What one step of indentation is in this file: a tab, or the fewest spaces a line of it starts with. */
function stepOf(text: string): string {
  let spaces = Infinity
  for (const [, tab, run] of text.slice(0, 100_000).matchAll(/^(?:(\t)|( +))\S/gm)) {
    if (tab !== undefined) return '\t'
    if (run !== undefined && run.length > 1) spaces = Math.min(spaces, run.length)
  }
  return ' '.repeat(spaces === Infinity || spaces > 8 ? 2 : spaces)
}

/** Types into the box as the person would, so the browser's own undo takes it back. */
function insert(area: HTMLTextAreaElement, text: string, onChange: (next: string) => void) {
  if (typeof document.execCommand === 'function' && document.execCommand('insertText', false, text)) return
  // Without it the text goes in all the same, and cannot be undone.
  area.setRangeText(text, area.selectionStart, area.selectionEnd, 'end')
  onChange(area.value)
}

export interface TextPlace {
  /** Counted from one; undefined leaves the text where it is. */
  readonly line?: number
  /** Whether the box takes the keyboard. */
  readonly focus: boolean
}

export function TextBox({ path, value, readOnly, place, onChange, onLine }: {
  path: string
  value: string
  readOnly: boolean
  /** Where to stand; each new object goes there again. */
  place: TextPlace
  onChange: (next: string) => void
  /** Hears the line the person is on. */
  onLine: (line: number) => void
}) {
  const t = useMessages(editorMessages)
  const hint = useId()
  const area = useRef<HTMLTextAreaElement>(null)
  const layer = useRef<HTMLDivElement>(null)
  const [free, setFree] = useState(false)
  const lines = useMemo(() => countLines(value), [value])
  const blocks = useMemo(() => Array.from({ length: Math.ceil(lines / BLOCK) }, (_, index) =>
    [index * BLOCK + 1, Math.min(lines, (index + 1) * BLOCK)] as const), [lines])
  const marked = place.line === undefined ? null : Math.min(Math.max(1, place.line), lines)

  const follow = useCallback(() => {
    if (area.current !== null && layer.current !== null) layer.current.style.transform = `translateY(${-area.current.scrollTop}px)`
  }, [])
  useLayoutEffect(() => {
    const box = area.current
    if (box === null) return
    if (place.line !== undefined) {
      // The numbers mark the line. Choosing its text would let the first key pressed take it away.
      const start = startOf(box.value, place.line)
      box.setSelectionRange(start, start)
      const height = parseFloat(getComputedStyle(box).lineHeight) || 20
      box.scrollTop = Math.max(0, (place.line - 1) * height - box.clientHeight / 2)
      box.scrollLeft = 0
      follow()
    }
    if (place.focus) box.focus({ preventScroll: true })
  }, [place, follow])

  const keyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    const box = event.currentTarget
    if (event.key === 'Escape' && !free && !readOnly) {
      event.preventDefault()
      event.stopPropagation()
      setFree(true)
      return
    }
    const plain = !event.shiftKey && !event.ctrlKey && !event.altKey && !event.metaKey
    if (event.key !== 'Tab' || !plain || free || readOnly || event.nativeEvent.isComposing) return
    event.preventDefault()
    const step = stepOf(box.value)
    const { value: whole, selectionStart, selectionEnd } = box
    if (!whole.slice(selectionStart, selectionEnd).includes('\n')) { insert(box, step, onChange); return }
    const first = whole.slice(0, selectionStart).lastIndexOf('\n') + 1
    const indented = whole.slice(first, selectionEnd).replace(/^(?=.)/gm, step)
    box.setSelectionRange(first, selectionEnd)
    insert(box, indented, onChange)
    box.setSelectionRange(first, first + indented.length)
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div dir="ltr" className="relative flex min-h-0 flex-1 overflow-hidden font-mono text-xs/5">
        <div aria-hidden className="relative shrink-0 overflow-hidden border-e border-border/70 bg-background text-end text-faint-foreground select-none"
          style={{ width: `calc(${Math.max(2, String(lines).length)}ch + 1.25rem)` }}>
          <div ref={layer} data-line-numbers className="relative py-2 pe-2.5 whitespace-pre tabular-nums">
            {marked !== null && <span className="absolute inset-x-0 bg-accent text-accent-foreground" style={{ top: `calc(0.5rem + ${marked - 1} * 1.25rem)` }}>
              <span className="block pe-2.5">{marked}</span>
            </span>}
            {blocks.map(([from, to]) => <Numbers key={from} from={from} to={to} />)}
          </div>
        </div>
        <textarea ref={area} dir="ltr" wrap="off" spellCheck={false} autoCapitalize="off" autoCorrect="off" autoComplete="off"
          aria-label={t('textOf', { path })} aria-describedby={readOnly ? undefined : hint} value={value} readOnly={readOnly}
          onChange={event => { setFree(false); onChange(event.target.value) }} onKeyDown={keyDown} onScroll={follow} onBlur={() => setFree(false)}
          onSelect={event => onLine(countLines(event.currentTarget.value.slice(0, event.currentTarget.selectionStart)))}
          // Each line of a prose file reads in its own direction, and all begin at the numbers: an Arabic
          // line of an unwrapped page would otherwise stand at the far end of its longest line.
          className={cn('min-w-0 flex-1 resize-none overflow-auto bg-transparent py-2 ps-3 pe-3 whitespace-pre outline-none focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset',
            SENTENCES.test(path) && '[text-align:-webkit-match-parent] [unicode-bidi:plaintext]')} />
      </div>
      {!readOnly && <p id={hint} role={free ? 'status' : undefined} className="shrink-0 px-3 pt-1.5 text-2xs text-faint-foreground pointer-coarse:sr-only">
        {t(free ? 'tabFree' : 'tabIndents')}
      </p>}
    </div>
  )
}
