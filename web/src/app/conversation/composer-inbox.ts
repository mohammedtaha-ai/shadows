// What another part of the page puts in the open message box: words and pictures the person sends
// when they are ready.
import { useEffect, useRef } from 'react'

export interface ComposerOffer { readonly text: string; readonly images: File[] }
type Receive = (offer: ComposerOffer) => void

const boxes: Receive[] = []

/** Answers whether a message box took it. */
export function offerToComposer(offer: ComposerOffer): boolean {
  const box = boxes.at(-1)
  box?.(offer)
  return box !== undefined
}

/** Words for the message box of the page being opened; the first box to appear takes them. */
let next: ComposerOffer | undefined
export function offerToNextComposer(offer: ComposerOffer): void {
  next = offer
}

export function useComposerInbox(receive: Receive): void {
  const latest = useRef(receive)
  useEffect(() => { latest.current = receive })
  useEffect(() => {
    const box: Receive = offer => latest.current(offer)
    boxes.push(box)
    if (next !== undefined) box(next)
    next = undefined
    return () => { boxes.splice(boxes.indexOf(box), 1) }
  }, [])
}
