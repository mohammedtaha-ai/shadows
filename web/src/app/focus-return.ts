// One job: where the keyboard goes when the control it was on is disabled or gone.

import { useCallback, useEffect, useRef } from 'react'

/** A key pressed now would reach nothing. */
export function adrift(): boolean {
  const at = document.activeElement
  return at === null || at === document.body || at.matches(':disabled')
}

/** Back to `control` while it can still be used, else to the message box, once the page has
 * drawn. Focus the person has put elsewhere stays there. */
export function returnFocus(control: HTMLElement | null): void {
  requestAnimationFrame(() => {
    if (!adrift()) return
    const usable = control !== null && control.isConnected && !control.matches(':disabled')
    const to = usable ? control : document.querySelector<HTMLElement>('[data-composer-input] textarea')
    to?.focus()
  })
}

/** For a control that goes while `busy`: tell the answer which one was pressed. When the wait
 * ends, or takes the control's whole card with it, the keyboard is given its place back. */
export function useFocusReturn(busy: boolean): (control: HTMLElement) => void {
  const pressed = useRef<HTMLElement | null>(null)
  const giveBack = useCallback(() => returnFocus(pressed.current), [])
  useEffect(() => busy ? giveBack : undefined, [busy, giveBack])
  return useCallback(control => { pressed.current = control }, [])
}

// The first message's page goes before the page of its conversation has a box.
let opening: string | null = null

/** The conversation a first message is about to open. */
export function openWithFocus(threadId: string): void {
  opening = threadId
}

/** Gives that conversation's box the keyboard when it first appears. */
export function useOpenedFocus(threadId: string | null): void {
  useEffect(() => {
    if (threadId === null || opening !== threadId) return
    opening = null
    returnFocus(null)
  }, [threadId])
}
