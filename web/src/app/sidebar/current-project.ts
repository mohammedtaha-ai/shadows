// One job: the project a screen without one works on — the URL's, then the last
// one this browser opened, then the first in the list.

import { useQuery } from '@tanstack/react-query'
import { useParams } from '@tanstack/react-router'
import { useEffect } from 'react'
import { type Project, projectsQuery } from '@/api/projects'

const KEY = 'shadows.last-project'

function stored(): string | null {
  try {
    return window.localStorage.getItem(KEY)
  } catch {
    return null
  }
}

/** The person's own project to start in. The hidden assistant project is AYLUL's
 * and is never one. */
export function useCurrentProject(): Project | undefined {
  const { projectId } = useParams({ strict: false })
  const projects = useQuery(projectsQuery).data?.filter((project) => !project.assistant)
  const inUrl = projects?.find((project) => project.id === projectId)
  const opened = inUrl?.id
  useEffect(() => {
    if (opened === undefined) return
    try {
      window.localStorage.setItem(KEY, opened)
    } catch {
      // Without storage the first project stands in.
    }
  }, [opened])
  const last = stored()
  return inUrl ?? projects?.find((project) => project.id === last) ?? projects?.[0]
}
