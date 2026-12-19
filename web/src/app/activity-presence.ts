// One job: carries the open conversation's activity state to the sidebar row of the
// same conversation, as primitive values only.

import { createContext, createElement, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import type { ActivityState } from './activity-motion'

interface Published {
  readonly state: ActivityState
  /** Who published it, so a publisher that went away cannot clear a newer one. */
  readonly publisher: symbol
}

interface Writer {
  publish(key: string, state: ActivityState, publisher: symbol): void
  clear(key: string, publisher: symbol): void
}

const keyOf = (projectId: string, threadId: string) => `${projectId}/${threadId}`
const WriterContext = createContext<Writer | null>(null)
const ReadContext = createContext<ReadonlyMap<string, Published>>(new Map())

// Written without JSX so the file may export hooks beside its provider.
export function ActivityPresenceProvider({ children }: { children: ReactNode }) {
  const [published, setPublished] = useState<ReadonlyMap<string, Published>>(new Map())
  const writer = useMemo<Writer>(() => ({
    publish(key, state, publisher) {
      setPublished((held) => {
        const known = held.get(key)
        if (known?.state === state && known.publisher === publisher) return held
        return new Map(held).set(key, { state, publisher })
      })
    },
    clear(key, publisher) {
      setPublished((held) => {
        if (held.get(key)?.publisher !== publisher) return held
        const next = new Map(held)
        next.delete(key)
        return next
      })
    },
  }), [])
  return createElement(WriterContext.Provider, { value: writer }, createElement(ReadContext.Provider, { value: published }, children))
}

/** The open conversation says what it is doing; the entry goes when it closes. */
export function usePublishActivity(projectId: string, threadId: string, state: ActivityState): void {
  const writer = useContext(WriterContext)
  const publisher = useRef(Symbol('activity-publisher'))
  const key = keyOf(projectId, threadId)
  useEffect(() => { writer?.publish(key, state, publisher.current) }, [writer, key, state])
  useEffect(() => {
    const mine = publisher.current
    return () => writer?.clear(key, mine)
  }, [writer, key])
}

/** What the conversation of this row last published, or `null` when it publishes nothing. */
export function useRowActivity(projectId: string, threadId: string): ActivityState | null {
  return useContext(ReadContext).get(keyOf(projectId, threadId))?.state ?? null
}
