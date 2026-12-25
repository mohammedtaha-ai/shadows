// One job: going from one thing that waits to the one after it, in the order of the day.
import { useRouter } from '@tanstack/react-router'
import { useRef } from 'react'
import { placeOf, rowId, useStanding } from '@/app/home'

/** Nothing waits, or that could not be read: Today says which. */
export function useNextWaiting(): () => void {
  const { day } = useStanding()
  const router = useRouter()
  const last = useRef<{ id: string; index: number } | null>(null)

  return () => {
    const waiting = (day?.waiting ?? []).map(({ project, item }) => {
      const place = placeOf(project.project_id, item.kind, item.at)
      return { id: rowId(item.kind, item.at), place, path: router.buildLocation(place).pathname }
    })
    if (waiting.length === 0) { void router.navigate({ to: '/today' }); return }
    const here = router.state.location.pathname
    const led = waiting.findIndex(({ id }) => id === last.current?.id)
    // The person may have gone to another one by hand; a page can hold several, and then the last one led to counts.
    const at = led >= 0 && waiting[led]!.path === here ? led : waiting.findIndex(({ path }) => path === here)
    const index = at >= 0 ? at + 1
      : led >= 0 ? led + 1
      // The last one was answered: what came after it stands in its place now.
      : last.current?.index ?? 0
    const to = index % waiting.length
    last.current = { id: waiting[to]!.id, index: to }
    void router.navigate(waiting[to]!.place)
  }
}
