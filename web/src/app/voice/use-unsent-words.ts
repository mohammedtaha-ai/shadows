// One job: spoken words that wait in a message box because they were not sent.
import { type Dispatch, type SetStateAction, useCallback, useEffect } from 'react'

/** `text` is the box's text now. What the person typed there is never replaced: every
 * change is made to the text as it is at that moment. `waiting` is the box's own: the words
 * waiting there, each with what its caller must send it again with. */
export function useUnsentWords<Sent>(text: string, setText: Dispatch<SetStateAction<string>>, waiting: Map<string, Sent | null>) {
  useEffect(() => {
    // Words the person sent, edited or removed there no longer wait: said again, they are new.
    for (const words of waiting.keys()) if (!text.includes(words)) waiting.delete(words)
  }, [text, waiting])

  /** Puts `words` after what is typed. Words already waiting there are not added again. */
  const keep = useCallback((words: string, sent: Sent | null = null) => {
    const there = waiting.has(words)
    waiting.set(words, sent ?? waiting.get(words) ?? null)
    setText(now => there && now.includes(words) ? now
      : now.trim() === '' ? words : `${now.trimEnd()} ${words}`)
  }, [setText, waiting])

  /** Takes `words` out again, sent after all; the rest of the box stays. */
  const sent = useCallback((words: string) => {
    if (!waiting.delete(words)) return
    setText(now => {
      const at = now.lastIndexOf(words)
      if (at === -1) return now
      const [before, after] = [now.slice(0, at).trimEnd(), now.slice(at + words.length).trimStart()]
      return before === '' || after === '' ? before + after : `${before} ${after}`
    })
  }, [setText, waiting])

  return { keep, sent }
}
