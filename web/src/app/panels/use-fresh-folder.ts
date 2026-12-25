// One job: reading the project's folder again after something may have written there.
import { useQueryClient } from '@tanstack/react-query'
import { useCallback, useEffect, useRef } from 'react'
import { invalidateFolder } from '@/api/code'
import { useProjectEvent } from '@/stream'

/** A turn that ends, a task that moves and a file saved in another window each write files. */
const WRITES = /^(Operation|ProjectFileSaved$|TaskProgressChanged$)/
/** Events of one moment are one read. */
const SETTLE_MS = 500

/** While this is mounted. A window that comes back is read again by the queries themselves. */
export function useFreshFolder(projectId: string): void {
  const cache = useQueryClient()
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  useEffect(() => () => clearTimeout(timer.current), [projectId])
  useProjectEvent(projectId, useCallback(event => {
    if (!WRITES.test(event.kind)) return
    clearTimeout(timer.current)
    timer.current = setTimeout(() => invalidateFolder(cache, projectId), SETTLE_MS)
  }, [cache, projectId]))
}
