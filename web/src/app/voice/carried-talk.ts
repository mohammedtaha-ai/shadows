// One job: the open microphone of a talk, on its way from a new conversation's page to the page
// of the conversation its first words made.
import type { Microphone } from './microphone'

/** A page that never opens must not leave the microphone on. */
const WAIT_MS = 10_000

/** The talk now on in this window; once `passed`, its microphone is another page's to close. */
let on: { readonly microphone: Microphone; passed: boolean } | null = null
let passed: { threadId: string; microphone: Microphone; timer: ReturnType<typeof setTimeout> } | null = null

function drop() {
  if (passed === null) return
  clearTimeout(passed.timer)
  passed.microphone.close()
  passed = null
}

/** Answers how this page ends the talk: it closes the microphone, unless the talk went on elsewhere. */
export function talkIsOn(microphone: Microphone): () => void {
  const mine = on = { microphone, passed: false }
  return () => {
    if (mine.passed) return
    if (on === mine) on = null
    microphone.close()
  }
}

/** The talk now on goes on at the page of `threadId`, which is about to open. Answers whether one is on. */
export function passTalk(threadId: string): boolean {
  if (on === null) return false
  drop()
  passed = { threadId, microphone: on.microphone, timer: setTimeout(drop, WAIT_MS) }
  on.passed = true
  on = null
  return true
}

/** The talk that was passed to `threadId`, once. */
export function takeTalk(threadId: string): Microphone | null {
  if (passed?.threadId !== threadId) return null
  clearTimeout(passed.timer)
  const { microphone } = passed
  passed = null
  return microphone
}
