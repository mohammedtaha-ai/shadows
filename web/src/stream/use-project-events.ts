import { useQueryClient } from '@tanstack/react-query'
import { useEffect, useState } from 'react'
import type { DurableEvent } from './frames'
import { holdProjectRefresh } from './refresh'
import { subscribeProjectStream } from './thread-registry'
import type { Connection } from './thread-stream'

/** Visible project views share delivery; replay reconciliation belongs to stream/. */
export function useProjectEvents(projectId: string | undefined): void {
  const client = useQueryClient()
  useEffect(() => {
    if (projectId === undefined) return
    return holdProjectRefresh(client, projectId)
  }, [client, projectId])
}

/** Hears each event of a project as it happens, and never one that is only replayed. `listener` must keep
 * its identity, or the page subscribes again. */
export function useProjectEvent(projectId: string, listener: (event: DurableEvent) => void): void {
  const client = useQueryClient()
  useEffect(() => subscribeProjectStream(client, projectId, {
    onDurable: (event, live) => { if (live) listener(event) },
  }), [client, projectId, listener])
}

/** The open project's stream connection, from the channel useProjectEvents holds;
 * undefined with no project. */
export function useProjectConnection(projectId: string | undefined): Connection | undefined {
  const client = useQueryClient()
  const [connection, setConnection] = useState<Connection>('connecting')
  useEffect(() => {
    if (projectId === undefined) return
    return subscribeProjectStream(client, projectId, { onState: state => setConnection(state.connection) })
  }, [client, projectId])
  return projectId === undefined ? undefined : connection
}
