// One job: coming back to the row a person left by, with the keyboard on it.
import { useEffect, useRef, useState } from 'react'

/** The row each visit of a page was left by. A visit is one entry of the browser's history, so Back finds
 * it and a new visit does not. */
const left = new Map<string, string>()

function visit(): string {
  return (window.history.state as { __TSR_key?: string } | null)?.__TSR_key ?? ''
}

export function leaveBy(row: string): void {
  left.set(visit(), row)
}

/** Someone has begun to write, or a dialog is open: the keyboard stays where it is. */
function taken(): boolean {
  const at = document.activeElement
  return ((at instanceof HTMLTextAreaElement || at instanceof HTMLInputElement) && at.value !== '') ||
    document.querySelector('[role="dialog"]') !== null
}

/** The row this visit was left by, or null. The keyboard goes to it once the page is drawn; when there is
 * none, or it is gone, to what `otherwise` finds. */
export function useRowReturn(otherwise: () => HTMLElement | null = () => null): string | null {
  const [row] = useState(() => left.get(visit()) ?? null)
  const instead = useRef(otherwise)
  // Once for each visit: what is drawn later must not move the keyboard.
  useEffect(() => {
    const frame = requestAnimationFrame(() => {
      if (taken()) return
      const back = [...document.querySelectorAll<HTMLElement>('[data-row]')].find(link => link.dataset.row === row)
      const to = back ?? instead.current()
      to?.focus()
    })
    return () => cancelAnimationFrame(frame)
  }, [row])
  return row
}
