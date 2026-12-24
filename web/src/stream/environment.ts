// One job: holding a project's `environment` stream while a component reads it: which of its
// commands run, and what each has printed.
import { useQueryClient, type QueryClient } from '@tanstack/react-query'
import { useSyncExternalStore } from 'react'
import { daemonOrigin } from '@/api/daemon-origin'
import { invalidateEnvironment, type EnvironmentEvent, type RunView } from '@/api/environment'
import { connectKey } from './multiplex-source'

export interface EnvironmentLive {
  /** By command id, running or ended. */
  readonly runs: Readonly<Record<string, RunView>>
  readonly lines: Readonly<Record<string, readonly string[]>>
}

const EMPTY: EnvironmentLive = { runs: {}, lines: {} }
const KEPT = 5_000

export function foldEnvironment(state: EnvironmentLive, event: EnvironmentEvent): EnvironmentLive {
  switch (event.type) {
    case 'run': {
      const { run } = event
      const again = state.runs[run.command_id]?.started_at !== run.started_at
      return { runs: { ...state.runs, [run.command_id]: run },
        lines: again ? { ...state.lines, [run.command_id]: [] } : state.lines }
    }
    case 'lines': {
      const before = state.lines[event.command_id] ?? []
      return { ...state, lines: { ...state.lines, [event.command_id]: [...before, ...event.lines].slice(-KEPT) } }
    }
    default:
      return state
  }
}

/** One follower per project in this tab: Core sends the output so far to a new subscription
 * only, so a second reader of the same project joins the first one's state. */
class Follower {
  state = EMPTY
  private listeners = new Set<() => void>()
  private source?: ReturnType<typeof connectKey>
  private retry?: ReturnType<typeof setTimeout>
  private frame?: ReturnType<typeof setTimeout>
  private failures = 0
  // Lines arrive in bursts, faster than a screen draws them.
  private waiting: EnvironmentEvent[] = []

  private readonly cache: QueryClient
  private readonly projectId: string

  constructor(cache: QueryClient, projectId: string) {
    this.cache = cache
    this.projectId = projectId
  }

  readonly subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    if (this.listeners.size === 1) this.open()
    return () => {
      this.listeners.delete(listener)
      if (this.listeners.size === 0) { this.release(); this.state = EMPTY }
    }
  }

  readonly read = () => this.state

  private show(state: EnvironmentLive) {
    this.state = state
    for (const listener of this.listeners) listener()
  }

  private release() {
    clearTimeout(this.retry)
    clearTimeout(this.frame)
    this.frame = undefined
    this.waiting = []
    this.source?.close()
    this.source = undefined
  }

  private open() {
    this.release()
    const active = this.source = connectKey(this.cache, 'environment', this.projectId, 0, `${daemonOrigin()}/api/streams`)
    let first = true
    const again = () => {
      if (active !== this.source) return
      this.release()
      this.failures += 1
      this.retry = setTimeout(() => this.open(), Math.min(10_000, 500 * 2 ** (this.failures - 1)))
    }
    for (const type of ['error', 'subscription-error', 'lagged']) active.addEventListener(type, again)
    active.addEventListener('changed', () => { void invalidateEnvironment(this.cache, this.projectId) })
    for (const type of ['run', 'lines']) {
      active.addEventListener(type, event => {
        if (active !== this.source) return
        this.failures = 0
        this.waiting.push(JSON.parse((event as MessageEvent<string>).data) as EnvironmentEvent)
        this.frame ??= setTimeout(() => {
          this.frame = undefined
          const events = this.waiting
          this.waiting = []
          // Core sends every run and its last lines again on each connection.
          this.show(events.reduce(foldEnvironment, first ? EMPTY : this.state))
          first = false
        }, 50)
      })
    }
  }
}

const followers = new WeakMap<QueryClient, Map<string, Follower>>()

function followerOf(cache: QueryClient, projectId: string): Follower {
  let mine = followers.get(cache)
  if (!mine) followers.set(cache, mine = new Map())
  let follower = mine.get(projectId)
  if (!follower) mine.set(projectId, follower = new Follower(cache, projectId))
  return follower
}

export function useEnvironment(projectId: string): EnvironmentLive {
  const follower = followerOf(useQueryClient(), projectId)
  return useSyncExternalStore(follower.subscribe, follower.read)
}
