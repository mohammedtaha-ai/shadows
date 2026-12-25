// One job: mark what an agent said as words that can be quoted.
import { type ReactNode, useContext } from 'react'
import { SpeakerContext } from './context'

/** `who` names the speaker where one pane holds several. */
export function Quotable({ who, children }: { who?: string; children: ReactNode }) {
  const speaker = useContext(SpeakerContext)
  if (speaker === null) return children
  return <div data-quote={who ?? speaker}>{children}</div>
}
