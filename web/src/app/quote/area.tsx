// One job: a pane whose replies can be quoted: it keeps the quotes, and draws the bar and the card.
import { type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { QuoteBar } from './bar'
import { QuoteCard } from './card'
import { QuotesContext, SpeakerContext } from './context'
import type { Anchor } from './floating'
import { type Quotable, quotableSelection, textOf } from './selection'
import type { Quote } from './wire'
import { useUnsent } from '../unsent'

interface Selected extends Quotable { readonly anchor: Anchor }
interface Opened { readonly quote: Quote; readonly anchor: Anchor; readonly record: boolean }

/** The first line of the words, where the bar sits. */
function anchorOf(range: Range): Anchor {
  const box = range.getClientRects?.()[0]
  const all = range.getBoundingClientRect?.()
  return { top: box?.top ?? 0, bottom: all?.bottom ?? 0, left: box?.left ?? 0, width: box?.width ?? 0 }
}

function read(kept: string): readonly Quote[] {
  try { return kept === '' ? [] : JSON.parse(kept) as Quote[] } catch { return [] }
}

/** Holds one conversation's quotes for as long as its message box holds its draft. */
export function QuoteArea({ speaker, place, children }: {
  speaker: string
  /** Where the conversation's unsent message is kept. */
  place: string
  children: ReactNode
}) {
  const area = useRef<HTMLDivElement>(null)
  const first = useRef<HTMLButtonElement>(null)
  const [kept, setKept] = useUnsent(place, 'quotes')
  const quotes = useMemo(() => read(kept), [kept])
  const setQuotes = useCallback((change: (now: readonly Quote[]) => readonly Quote[]) => {
    setKept(now => { const next = change(read(now)); return next.length === 0 ? '' : JSON.stringify(next) })
  }, [setKept])
  const [selected, setSelected] = useState<Selected | null>(null)
  const [opened, setOpened] = useState<Opened | null>(null)

  useEffect(() => {
    let frame: number | undefined
    let pressed = false
    const look = () => {
      frame = undefined
      // Focus in the bar, or in what its microphone opened, keeps the bar as it is.
      if (document.activeElement?.closest('[data-quote-layer], [data-slot="popover-content"]') != null) return
      const found = pressed || area.current === null ? null : quotableSelection(area.current)
      const anchor = found && anchorOf(found.range)
      // Words scrolled out of the window take their bar with them.
      setSelected(found && anchor && anchor.bottom >= 0 && anchor.top <= window.innerHeight ? { ...found, anchor } : null)
    }
    const soon = () => { frame ??= requestAnimationFrame(look) }
    const down = (event: PointerEvent) => {
      if ((event.target as Element).closest('[data-quote-layer], [data-slot="popover-content"]') === null) pressed = true
    }
    const up = () => { pressed = false; soon() }
    document.addEventListener('selectionchange', soon)
    document.addEventListener('pointerdown', down)
    document.addEventListener('pointerup', up)
    document.addEventListener('pointercancel', up)
    document.addEventListener('scroll', soon, true)
    window.addEventListener('resize', soon)
    return () => {
      if (frame !== undefined) cancelAnimationFrame(frame)
      document.removeEventListener('selectionchange', soon)
      document.removeEventListener('pointerdown', down)
      document.removeEventListener('pointerup', up)
      document.removeEventListener('pointercancel', up)
      document.removeEventListener('scroll', soon, true)
      window.removeEventListener('resize', soon)
    }
  }, [])

  const barShown = selected !== null && opened === null
  useEffect(() => {
    if (!barShown) return
    const keys = (event: KeyboardEvent) => {
      const focus = document.activeElement
      if (focus?.matches('input, textarea, [contenteditable="true"]')) return
      if (event.key === 'Tab' && !event.shiftKey && focus?.closest('[data-quote-layer]') == null) {
        event.preventDefault()
        first.current?.focus()
      } else if (event.key === 'Escape') {
        window.getSelection()?.removeAllRanges()
        setSelected(null)
      }
    }
    document.addEventListener('keydown', keys, true)
    return () => document.removeEventListener('keydown', keys, true)
  }, [barShown])

  const open = (record: boolean) => {
    if (selected === null) return
    const quote = { id: crypto.randomUUID(), text: textOf(selected.range), reply: '', who: selected.who }
    setSelected(null)
    setOpened({ quote, anchor: selected.anchor, record })
  }
  // Not on a touch screen: the box's focus would raise the keyboard over the reply being read.
  const toMessageBox = () => {
    if (!window.matchMedia?.('(pointer: coarse)').matches) area.current?.querySelector<HTMLTextAreaElement>('[data-composer-input] textarea')?.focus()
  }
  const close = () => { setOpened(null); toMessageBox() }
  const keep = (reply: string) => {
    if (opened === null) return
    const next = { ...opened.quote, reply: reply.trim() }
    setQuotes(now => now.some(quote => quote.id === next.id)
      ? now.map(quote => (quote.id === next.id ? next : quote))
      : [...now, next])
    close()
  }

  const edit = useCallback((quote: Quote, at: DOMRect) => {
    setOpened({ quote, anchor: { top: at.top, bottom: at.bottom, left: at.left, width: at.width }, record: false })
  }, [])
  const remove = useCallback((ids: readonly string[]) => {
    setQuotes(now => now.filter(quote => !ids.includes(quote.id)))
    setOpened(now => (now !== null && ids.includes(now.quote.id) ? null : now))
  }, [setQuotes])
  const value = useMemo(() => ({ quotes, edit, remove }), [quotes, edit, remove])

  return (
    <QuotesContext.Provider value={value}>
      <SpeakerContext.Provider value={speaker}>
        <div ref={area} className="contents">{children}</div>
      </SpeakerContext.Provider>
      {barShown && <QuoteBar anchor={selected.anchor} first={first} onQuote={() => open(false)} onSpeak={() => open(true)} />}
      {opened !== null && <QuoteCard key={opened.quote.id} quote={opened.quote} anchor={opened.anchor} record={opened.record}
        onKeep={keep} onClose={close} />}
    </QuotesContext.Provider>
  )
}
