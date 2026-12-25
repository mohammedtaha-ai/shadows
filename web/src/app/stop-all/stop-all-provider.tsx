// One job: owning whether the dialog that stops everything is open.
import { useQueryClient } from '@tanstack/react-query'
import { type ReactNode, useCallback, useState } from 'react'
import { invalidateStanding } from '@/api/standing'
import { StopAllContext } from './stop-all-context'
import { StopAllDialog } from './stop-all-dialog'
import { useStops } from './use-stops'

export function StopAllProvider({ children }: { children: ReactNode }) {
  const client = useQueryClient()
  const [open, setOpen] = useState(false)
  const stops = useStops()
  const { clear } = stops
  const begin = useCallback(() => {
    clear()
    setOpen(true)
    // What it names must be what works now, also where a stream was lost.
    void invalidateStanding(client)
  }, [clear, client])
  return (
    <StopAllContext value={begin}>
      {children}
      <StopAllDialog open={open} onOpenChange={setOpen} stops={stops} />
    </StopAllContext>
  )
}
