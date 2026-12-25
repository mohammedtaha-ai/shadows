// One job: the small bar beside selected words.
import { Quote as QuoteIcon } from 'lucide-react'
import type { RefObject } from 'react'
import { MicButton } from '@/app/voice'
import { Button } from '@/components/ui/button'
import { type Anchor, Floating } from './floating'

export function QuoteBar({ anchor, first, onQuote, onSpeak }: {
  anchor: Anchor
  /** Where Tab lands. */
  first: RefObject<HTMLButtonElement | null>
  onQuote: () => void
  onSpeak: () => void
}) {
  const touch = window.matchMedia?.('(pointer: coarse)').matches ?? false
  return (
    <Floating anchor={anchor} below={touch} role="toolbar" aria-label="Selected words" className="flex items-center gap-0.5 p-1"
      // A press on the bar must not undo the selection it acts on.
      onPointerDown={event => event.preventDefault()} onMouseDown={event => event.preventDefault()}>
      <Button ref={first} type="button" size="sm" variant="ghost" onClick={onQuote}>
        <QuoteIcon aria-hidden />Quote
      </Button>
      <MicButton phase="idle" label="Speak a reply" onStart={onSpeak} onStop={() => {}} />
    </Floating>
  )
}
