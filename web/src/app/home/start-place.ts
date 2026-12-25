// One job: whether Start's box stands high, over rows that need the page's room.
import { useEffect, useRef, useState } from 'react'
import { storedFlag } from '../stored-flag'
import { useStanding } from './feed'

/** Whether there were rows the last time, so the page opens where it will most likely stay. */
const listed = storedFlag('shadows.start-listed', false)

export const messageBox = () => document.querySelector<HTMLTextAreaElement>('main [data-composer-input] textarea')

/** The box rises when there is something to list, and only while nothing is written in it: words under a
 * person's hands never move. Once up it stays up for the visit; it comes down only when the visit's first
 * reading finds nothing. */
export function useStartRaised(): boolean {
  const { day } = useStanding()
  const rows = day === undefined ? undefined : day.waiting.length + day.stopped.length + day.working.length > 0
  const last = listed.useValue()
  const [raised, setRaised] = useState(rows ?? last)
  const settled = useRef(rows !== undefined)
  useEffect(() => {
    if (rows === undefined) return
    const frame = requestAnimationFrame(() => {
      listed.set(rows)
      const first = !settled.current
      settled.current = true
      if ((messageBox()?.value ?? '') !== '') return
      if (rows) setRaised(true)
      else if (first) setRaised(false)
    })
    return () => cancelAnimationFrame(frame)
  }, [rows])
  return raised
}
