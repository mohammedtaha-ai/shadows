// One job: the card a quote is answered in.
import { tr } from '@/i18n'
import { ArrowUp, X } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { useDictation } from '@/app/voice'
import { Button } from '@/components/ui/button'
import { type Anchor, Floating } from './floating'
import type { Quote } from './wire'

export function QuoteCard({ quote, anchor, record, onKeep, onClose }: {
  quote: Quote
  anchor: Anchor
  /** Opened by the microphone: already recording. */
  record: boolean
  onKeep: (reply: string) => void
  onClose: () => void
}) {
  const [reply, setReply] = useState(quote.reply)
  const field = useRef<HTMLTextAreaElement>(null)
  const dictation = useDictation(words => {
    setReply(now => (now.trim() === '' ? words : `${now.trimEnd()} ${words}`))
    field.current?.focus()
  }, { sends: false, label: tr('quote.speakYourReply') })

  const start = useRef(dictation.start)
  useEffect(() => {
    // A frame later: the card is placed, and can take the focus.
    const soon = setTimeout(() => {
      field.current?.focus()
      if (record) void start.current()
    })
    return () => clearTimeout(soon)
  }, [record])

  // A press elsewhere closes a card nothing was written in; written words stay.
  const untouched = reply === quote.reply
  const close = useRef(onClose)
  useEffect(() => { close.current = onClose })
  useEffect(() => {
    if (!untouched) return
    const outside = (event: PointerEvent) => {
      const target = event.target as Element
      if (target.closest('[data-quote-layer], [data-slot="popover-content"]') === null) close.current()
    }
    document.addEventListener('pointerdown', outside)
    return () => document.removeEventListener('pointerdown', outside)
  }, [untouched])

  return (
    <Floating anchor={anchor} role="dialog" aria-label={tr('quote.replyTo', { who: quote.who })} className="w-[min(23rem,calc(100vw-1rem))] p-2.5"
      onKeyDown={event => {
        if (event.key !== 'Escape' || event.nativeEvent.isComposing) return
        event.stopPropagation()
        onClose()
      }}>
      <div className="flex items-start gap-1.5">
        <blockquote dir="auto" title={quote.text}
          className="line-clamp-2 min-w-0 flex-1 border-s-2 border-accent-line/70 ps-2.5 text-start text-xs leading-5 text-muted-foreground [unicode-bidi:plaintext]">
          {quote.text}
        </blockquote>
        <Button type="button" size="icon-sm" variant="ghost" aria-label={tr('quote.close')} className="-me-1 -mt-1 text-muted-foreground" onClick={onClose}>
          <X aria-hidden />
        </Button>
      </div>
      {dictation.strip && <div className="mt-2">{dictation.strip}</div>}
      <div className="mt-2 flex items-end gap-1">
        <textarea ref={field} dir="auto" rows={1} value={reply} aria-label={tr('quote.replyTo', { who: quote.who })} placeholder={tr('quote.replyTo', { who: quote.who })}
          className="field-sizing-content max-h-32 min-h-8 min-w-0 flex-1 resize-none self-center bg-transparent px-1.5 py-1 text-start text-sm outline-none placeholder:text-faint-foreground"
          onChange={event => setReply(event.target.value)}
          onKeyDown={event => {
            if (event.key !== 'Enter' || event.shiftKey || event.nativeEvent.isComposing) return
            event.preventDefault()
            onKeep(reply)
          }} />
        {dictation.button}
        <Button type="button" size="icon" variant="ghost" aria-label={tr('quote.keepReply')} title={tr('quote.keepReply')} className="rounded-xl text-accent-line"
          onClick={() => onKeep(reply)}>
          <ArrowUp aria-hidden />
        </Button>
      </div>
    </Floating>
  )
}
