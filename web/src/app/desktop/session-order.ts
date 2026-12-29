// One job: the order sessions stand in.
import type { Session } from '@/desktop'

const RANK = { waiting: 0, running: 1, ended: 2 } as const

/** Whoever waits for the person first, then what works, then what ended; the latest first in each. */
export const inOrder = (sessions: readonly Session[]): Session[] => [...sessions].sort((a, b) =>
  RANK[a.state] - RANK[b.state] || Date.parse(b.updatedAt) - Date.parse(a.updatedAt) || a.id.localeCompare(b.id))
