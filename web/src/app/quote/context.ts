// What a conversation's pane shares between its replies and its message box.
import { createContext, useContext } from 'react'
import type { Quote } from './wire'

export interface Quotes {
  readonly quotes: readonly Quote[]
  /** Opens a kept quote to change its reply. */
  edit: (quote: Quote, at: DOMRect) => void
  /** Drops quotes: one the person removed, or all a send has taken. */
  remove: (ids: readonly string[]) => void
}

const NONE: Quotes = { quotes: [], edit: () => {}, remove: () => {} }

export const QuotesContext = createContext<Quotes>(NONE)
/** Who speaks in this pane; `null` where nothing can be quoted. */
export const SpeakerContext = createContext<string | null>(null)

/** Outside a quote area: no quotes. */
export const useQuotes = () => useContext(QuotesContext)
