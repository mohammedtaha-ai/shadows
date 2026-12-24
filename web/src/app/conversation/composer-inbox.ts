// What another part of the page puts in the open message box: words and pictures the person sends
// when they are ready.
import { useEffect, useRef } from 'react'

export interface ComposerOffer { readonly text: string; readonly images: File[] }
interface Box { readonly receive: (offer: ComposerOffer) => void; readonly send: () => void }

const boxes: Box[] = []

/** Answers whether a message box took it. */
export function offerToComposer(offer: ComposerOffer): boolean {
  const box = boxes.at(-1)
  box?.receive(offer)
  return box !== undefined
}

/** Presses the open message box's Send; answers whether there is one. */
export function sendComposer(): boolean {
  const box = boxes.at(-1)
  box?.send()
  return box !== undefined
}

/** Words for the message box of the page being opened; the first box to appear takes them. */
let next: ComposerOffer | undefined
export function offerToNextComposer(offer: ComposerOffer): void {
  next = offer
}

export function useComposerInbox(open: Box): void {
  const latest = useRef(open)
  useEffect(() => { latest.current = open })
  useEffect(() => {
    const box: Box = { receive: offer => latest.current.receive(offer), send: () => latest.current.send() }
    boxes.push(box)
    if (next !== undefined) box.receive(next)
    next = undefined
    return () => { boxes.splice(boxes.indexOf(box), 1) }
  }, [])
}
