// One job: holding a project's `environment` stream while a component is mounted: which of its
// commands run, and what each has printed.
import { useQueryClient } from '@tanstack/react-query'
import { useEffect, useState } from 'react'
import { daemonOrigin } from '@/api/daemon-origin'
import { invalidateEnvironment, type EnvironmentEvent, type RunView } from '@/api/environment'
import { connectKey } from './multiplex-source'

export interface EnvironmentLive {
  /** By command id, running or ended. */
  readonly runs: Readonly<Record<string, RunView>>
  readonly lines: Readonly<Record<string, readonly string[]>>
  /** Core answered this connection; until then nothing shown is known to be current. */
  readonly ready: boolean
}

const EMPTY: EnvironmentLive = { runs: {}, lines: {}, ready: false }
const KEPT = 5_000

export function foldEnvironment(state: EnvironmentLive, event: EnvironmentEvent): EnvironmentLive {
  switch (event.type) {
    case 'run': {
      const { run } = event
      const again = state.runs[run.command_id]?.started_at !== run.started_at
      return { ready: true, runs: { ...state.runs, [run.command_id]: run },
        lines: again ? { ...state.lines, [run.command_id]: [] } : state.lines }
    }
    case 'lines': {
      const before = state.lines[event.command_id] ?? []
      return { ...state, ready: true, lines: { ...state.lines, [event.command_id]: [...before, ...event.lines].slice(-KEPT) } }
    }
    default:
      return state
  }
}

export function useEnvironment(projectId: string): EnvironmentLive {
  const cache = useQueryClient()
  const [held, setHeld] = useState<{ id: string; state: EnvironmentLive }>({ id: projectId, state: EMPTY })
  useEffect(() => {
    let source: ReturnType<typeof connectKey> | undefined
    let retry: ReturnType<typeof setTimeout> | undefined
    let failures = 0
    // Lines arrive in bursts, faster than a screen draws them.
    let waiting: EnvironmentEvent[] = []
    let frame: ReturnType<typeof setTimeout> | undefined
    const flush = () => {
      frame = undefined
      const events = waiting
      waiting = []
      setHeld(previous => ({ id: projectId, state: events.reduce(foldEnvironment, previous.id === projectId ? previous.state : EMPTY) }))
    }
    const release = () => { clearTimeout(retry); source?.close(); source = undefined }
    const open = () => {
      release()
      // Core sends every run and its last lines again on each connection.
      waiting = []
      setHeld({ id: projectId, state: EMPTY })
      const active = source = connectKey(cache, 'environment', projectId, 0, `${daemonOrigin()}/api/streams`)
      const again = () => {
        if (active !== source) return
        release()
        failures += 1
        retry = setTimeout(open, Math.min(10_000, 500 * 2 ** (failures - 1)))
      }
      active.addEventListener('error', again)
      active.addEventListener('subscription-error', again)
      active.addEventListener('lagged', again)
      active.addEventListener('changed', () => { void invalidateEnvironment(cache, projectId) })
      for (const type of ['run', 'lines']) {
        active.addEventListener(type, event => {
          if (active !== source) return
          failures = 0
          waiting.push(JSON.parse((event as MessageEvent<string>).data) as EnvironmentEvent)
          frame ??= setTimeout(flush, 50)
        })
      }
    }
    open()
    return () => { clearTimeout(frame); release() }
  }, [cache, projectId])
  return held.id === projectId ? held.state : EMPTY
}
