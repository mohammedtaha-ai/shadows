// One job: the reply text shown while a turn streams, and how long it stays.
//
// The streamed text is transient; the reply's durable form is the turn's
// AgentMessage entries, which reach the entries list only after a refetch. The
// stream announces an entry (a durable `ThreadEntryAppended`) before the
// `turn-end` that drops the streamed text, but the refetch it triggers lands
// later, so dropping the reply at turn-end would hide it until the refetch
// lands. The streamed text therefore stays until the entries list
// holds every agent entry it was cut at, or, when it was cut at none
// (a turn stopped mid-sentence), until a head read that began after the turn
// ended has completed. While it is shown, the messages it stands in for are hidden, so a
// message is never on screen twice. A tool call or a subagent is never hidden:
// the text is cut where each was announced, so the list draws it between the
// paragraphs it ran between, as it will once the turn has ended.

/** The turn's text up to one announced agent entry. */
export interface Cut {
  /** The announced entry's ordinal: this text came before it. */
  readonly ordinal: number
  /** The entry is an AgentMessage: this text stands in for it. */
  readonly message: boolean
  /** What streamed since the last cut; '' when the entry followed another at once. */
  readonly text: string
}

export interface ReplyState {
  /** The turn whose text this is, or `null` when there is none. */
  readonly op: string | null
  /** The turn's text cut at each agent entry announced so far, in order. */
  readonly cuts: readonly Cut[]
  /** How much of the turn's streamed text `cuts` hold. */
  readonly consumed: number
  /** Text of the message still streaming. */
  readonly tail: string
  /** The stream is still delivering this text. */
  readonly live: boolean
}

export type ReplyAction =
  /** The running turn's streamed text as it stands (`op` null: no turn runs;
   * `text` undefined: its text is gone — the turn ended or the stream broke). */
  | { type: 'stream'; op: string | null; text: string | undefined }
  /** A live `ThreadEntryAppended` for an agent entry (`message`: an
   * AgentMessage), with the stream's text by turn at that instant: the text
   * before the entry ends there. */
  | { type: 'agent-entry'; ordinal: number; message: boolean; streaming: Readonly<Record<string, string>> }

const NO_CUTS: readonly Cut[] = []

export const initialReply: ReplyState = {
  op: null,
  cuts: NO_CUTS,
  consumed: 0,
  tail: '',
  live: false,
}

export function replyReducer(state: ReplyState, action: ReplyAction): ReplyState {
  switch (action.type) {
    case 'stream': {
      const { op, text } = action
      if (op === null || text === undefined || text === '') {
        return state.live ? { ...state, live: false } : state
      }
      // A different turn, or the same one streaming again after a break (the
      // text before the break is never resent): start over.
      if (op !== state.op || !state.live) {
        return { ...initialReply, op, tail: text, live: true }
      }
      return { ...state, tail: text.slice(state.consumed) }
    }
    case 'agent-entry': {
      const begun = state.op !== null && state.live ? state : startedBy(action.streaming)
      if (begun === null || begun.op === null) return state
      const streamed = action.streaming[begun.op]
      const tail = streamed === undefined ? begun.tail : streamed.slice(begun.consumed)
      return {
        ...begun,
        cuts: [...begun.cuts, { ordinal: action.ordinal, message: action.message, text: tail }],
        consumed: begun.consumed + tail.length,
        tail: '',
      }
    }
  }
}

/** The reply of the one turn whose text streams. The page hears of text a moment after the
 * stream does, so a short message may be saved before its `stream` action came. */
function startedBy(streaming: Readonly<Record<string, string>>): ReplyState | null {
  const turns = Object.entries(streaming).filter(([, text]) => text !== '')
  const [only] = turns
  return turns.length === 1 && only !== undefined ? { ...initialReply, op: only[0], tail: only[1], live: true } : null
}

/** What the entries list currently holds, and what is known about the turn. */
interface Durable {
  /** Ordinals in the fetched entries list. */
  readonly ordinals: ReadonlySet<number>
  /** The newest head read that completed, by the number it was given when it began. */
  readonly completedGeneration: number
  /** The newest head read's number when the reply's turn was learned to have ended, if it has:
   * a read that began before then may not hold the turn's last entries. */
  readonly endedGeneration: number | null
}

export interface ShownReply {
  /** The text cut at each announced agent entry, drawn before that entry.
   * The same array while no entry is announced, so a delta leaves it alone. */
  readonly cuts: readonly Cut[]
  /** The text after the last cut, drawn after the turn's rows. */
  readonly tail: string
  /** Still streaming: draw the cursor. */
  readonly live: boolean
  /** The messages this text stands in for; the list does not show them. */
  readonly hidden: ReadonlySet<number>
}

export function shownReply(state: ReplyState, durable: Durable): ShownReply | null {
  if (state.op === null) return null
  if (!state.live) {
    const covered =
      state.cuts.length > 0 && state.cuts.every((cut) => durable.ordinals.has(cut.ordinal))
    const refetchedAfterEnd = durable.endedGeneration !== null && durable.completedGeneration > durable.endedGeneration
    if (covered || refetchedAfterEnd) return null
  }
  if (state.tail === '' && state.cuts.every((cut) => cut.text === '')) return null
  return {
    cuts: state.cuts,
    tail: state.tail,
    live: state.live,
    hidden: new Set(state.cuts.filter((cut) => cut.message).map((cut) => cut.ordinal)),
  }
}
