// One job: what was asked to stop, each once, and what became of it.
import { useQueryClient } from '@tanstack/react-query'
import { useCallback, useMemo, useRef, useState } from 'react'
import { invalidateStanding, type StandingWorking } from '@/api/standing'
import { type Placed, rowId } from '@/app/home'
import { type Outcome, stopOne } from './stop-one'

export type Working = Placed<StandingWorking>

export interface Told {
  readonly row: Working
  readonly state: 'stopping' | 'refused' | Outcome
  readonly error?: Error
  /** When this was learned, in Unix seconds. */
  readonly at: number
}

/** One turn or attempt: the next one in the same place has another name. */
export const nameOf = ({ item }: Working): string => `${rowId('working', item.at)}@${item.started_at}`

export interface Stops {
  readonly told: ReadonlyMap<string, Told>
  readonly stop: (rows: readonly Working[]) => void
  /** Leaves only what is still being stopped, for a list that begins again. */
  readonly clear: () => void
}

/** Lives as long as the page: a dialog that closes stops nothing half way, and one that opens again knows of it. */
export function useStops(): Stops {
  const client = useQueryClient()
  const [told, setTold] = useState<ReadonlyMap<string, Told>>(new Map())
  // A second press may come before the page is drawn again.
  const latest = useRef(told)
  const set = useCallback((next: ReadonlyMap<string, Told>) => { latest.current = next; setTold(next) }, [])

  const stop = useCallback((rows: readonly Working[]) => {
    const say = (row: Working, state: Told['state'], error?: Error) =>
      set(new Map(latest.current).set(nameOf(row), { row, state, at: Date.now() / 1000, ...(error && { error }) }))
    const asked = rows.filter(row => latest.current.get(nameOf(row))?.state !== 'stopping')
    asked.forEach(row => say(row, 'stopping'))
    const one = (row: Working) => stopOne(client, row).then(
      outcome => say(row, outcome),
      (error: unknown) => say(row, 'refused', error instanceof Error ? error : new Error(String(error))),
    )
    // Core tells a Planner of each task that stopped. One that still works keeps that waiting, and its own stop
    // sends nothing on; one that was stopped first would begin again.
    const tasks = new Map<string, Promise<void>[]>()
    const isTask = ({ item }: Working) => item.at.attempt_id !== null
    for (const row of asked.filter(isTask)) {
      const { project_id } = row.project
      tasks.set(project_id, [...tasks.get(project_id) ?? [], one(row)])
    }
    const others = asked.filter(row => !isTask(row)).map(async row => {
      if (row.item.agent === 'Planner') await Promise.all(tasks.get(row.project.project_id) ?? [])
      await one(row)
    })
    void Promise.all([...others, ...[...tasks.values()].flat()]).then(() => invalidateStanding(client))
  }, [client, set])

  const clear = useCallback(() => set(new Map([...latest.current].filter(([, { state }]) => state === 'stopping'))), [set])
  return useMemo(() => ({ told, stop, clear }), [told, stop, clear])
}
