import { useQuery } from '@tanstack/react-query'
import { useEffect, useState, type ReactNode } from 'react'
import { projectsQuery } from '@/api/projects'
import { daemonOrigin } from '@/api/daemon-origin'
import { DraftsContext, type Drafts } from './settings-drafts'

export function SettingsDraftProvider({ children }: { children: ReactNode }) {
  return <ScopedDrafts key={daemonOrigin()}>{children}</ScopedDrafts>
}

function ScopedDrafts({ children }: { children: ReactNode }) {
  const [drafts] = useState<Drafts>(() => new Map())
  const projects = useQuery({ ...projectsQuery, enabled: false })
  useEffect(() => {
    if (!projects.data) return
    const live = new Set(projects.data.map(p => p.id))
    for (const key of drafts.keys()) {
      if (!live.has(key.slice(0, key.lastIndexOf(':')))) drafts.delete(key)
    }
  }, [projects.data, drafts])
  useEffect(() => {
    function warn(event: BeforeUnloadEvent) {
      if ([...drafts.values()].some(entry => entry.draft !== undefined)) {
        event.preventDefault()
        event.returnValue = true
      }
    }
    window.addEventListener('beforeunload', warn)
    return () => window.removeEventListener('beforeunload', warn)
  }, [drafts])
  return <DraftsContext.Provider value={drafts}>{children}</DraftsContext.Provider>
}
