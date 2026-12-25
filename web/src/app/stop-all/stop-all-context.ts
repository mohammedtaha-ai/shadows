// One job: the way to the one dialog that stops everything, there only while something works.
import { createContext, useContext } from 'react'
import { useStanding } from '@/app/home'

export const StopAllContext = createContext<(() => void) | null>(null)

/** Opens it; null while nothing works. */
export function useStopAll(): (() => void) | null {
  const open = useContext(StopAllContext)
  const { day } = useStanding()
  return day !== undefined && day.working.length > 0 ? open : null
}
