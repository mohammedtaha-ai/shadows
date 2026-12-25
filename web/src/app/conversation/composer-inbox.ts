// What another part of the page puts in the open message box: words and pictures the person sends
// when they are ready, or a message they sent before that goes again beside them.
import { useEffect, useRef } from 'react'

export interface ComposerOffer { readonly text: string; readonly images: File[] }

/** What the person sent in one turn; its pictures are Core's already. */
export interface SentMessage {
  readonly threadId: string
  readonly operationId: string
  readonly text: string
  readonly attachments: readonly string[]
}

type Delivery = Promise<'delivered' | 'failed'>
interface Box {
  readonly threadId: string | null
  readonly receive: (offer: ComposerOffer) => void
  readonly send: () => void
  readonly again: (message: SentMessage) => Delivery | null
}

const boxes: Box[] = []

/** Answers whether a message box took it. */
export function offerToComposer(offer: ComposerOffer): boolean {
  const box = boxes.at(-1)
  box?.receive(offer)
  return box !== undefined
}

/** Whether there is a message box to give something to. */
export const hasMessageBox = (): boolean => boxes.length > 0

/** Presses the open message box's Send; answers whether there is one. */
export function sendComposer(): boolean {
  const box = boxes.at(-1)
  box?.send()
  return box !== undefined
}

/** Sends `message` again as a new turn of its conversation, by that conversation's own box and with
 * the settings it holds now. What the box holds stays. `null` when it cannot be sent now. */
export function sendAgain(message: SentMessage): Delivery | null {
  return boxes.findLast(box => box.threadId === message.threadId)?.again(message) ?? null
}

export function useComposerInbox(open: Box): void {
  const latest = useRef(open)
  useEffect(() => { latest.current = open })
  useEffect(() => {
    const box: Box = {
      get threadId() { return latest.current.threadId },
      receive: offer => latest.current.receive(offer),
      send: () => latest.current.send(),
      again: message => latest.current.again(message),
    }
    boxes.push(box)
    return () => { boxes.splice(boxes.indexOf(box), 1) }
  }, [])
}
