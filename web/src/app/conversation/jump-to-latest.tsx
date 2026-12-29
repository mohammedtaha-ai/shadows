// One job: the floating control that returns a reader who is away from the end to the live
// output, wearing NYLRA while the conversation works and an arrow once it rests.

import { tr } from '@/i18n'
import { ArrowDown } from 'lucide-react'
import { useReducedMotion } from 'motion/react'
import { useState } from 'react'
import { ActivityMark, type ActivityState } from '../activity-mark'

const COARSE = '(pointer: coarse)'

export function JumpToLatest({ state, onJump }: { state: ActivityState; onJump: () => void }): React.JSX.Element {
  const [pointed, setPointed] = useState(false)
  const reduced = useReducedMotion() === true
  const coarse = typeof window !== 'undefined' && window.matchMedia?.(COARSE).matches === true
  // The mark while the activity runs; the arrow when it rests, on hover or focus, and always for touch.
  const working = state !== 'idle'
  const arrow = !working || pointed
  const fade = reduced ? '' : 'transition-opacity duration-[140ms]'
  return (
    <button
      type="button"
      aria-label={tr('conversation.jumpToLatestMessage')}
      onClick={onJump}
      onPointerEnter={(event) => { if (event.pointerType === 'mouse') setPointed(true) }}
      onPointerLeave={() => setPointed(false)}
      onFocus={(event) => setPointed(event.currentTarget.matches(':focus-visible'))}
      onBlur={() => setPointed(false)}
      className="surface-panel absolute bottom-3 left-1/2 flex size-11 -translate-x-1/2 items-center justify-center rounded-full text-accent-line outline-none focus-visible:ring-2 focus-visible:ring-accent-line"
    >
      {working && (
        <span aria-hidden className={`absolute inset-0 flex items-center justify-center ${fade} ${arrow ? 'opacity-0' : 'opacity-100'}`}>
          <ActivityMark key={state} state={state} size={33} />
        </span>
      )}
      <ArrowDown aria-hidden className={`size-5 ${working ? `absolute ${fade} ${arrow ? 'opacity-100' : 'opacity-0'}` : ''}`} />
      {working && coarse && <ArrowDown aria-hidden data-cue className="absolute bottom-1 right-1 size-3 opacity-80" />}
    </button>
  )
}
