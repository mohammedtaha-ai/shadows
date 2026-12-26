// One job: who records in this window now, so that a live call can take the microphone.
import { useEffect, useRef } from 'react'

const recording = new Set<() => void>()

/** Ends every dictation and talk mode. */
export function endListening() {
  for (const end of recording) end()
}

export function useEndListening(end: () => void) {
  const latest = useRef(end)
  useEffect(() => { latest.current = end })
  useEffect(() => {
    const stop = () => latest.current()
    recording.add(stop)
    return () => { recording.delete(stop) }
  }, [])
}
