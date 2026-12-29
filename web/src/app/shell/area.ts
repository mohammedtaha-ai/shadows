// One job: which part of the app a page belongs to, and the page each part was last left on.
import { useQuery } from '@tanstack/react-query'
import { useLocation, useRouter } from '@tanstack/react-router'
import { useEffect } from 'react'
import { threadQuery } from '@/api/threads'

export type Area = 'home' | 'projects' | 'aylul' | 'capabilities'

const ROOTS: Record<Area, string> = {
  home: '/', projects: '/projects', aylul: '/aylul', capabilities: '/extensions',
}
// Where the person was before the rail existed is still the page to return to.
const KEYS: Record<Area, string> = {
  home: 'shadows.area.last.home', projects: 'shadows.workspace.last.shadows',
  aylul: 'shadows.workspace.last.aylul', capabilities: 'shadows.area.last.capabilities',
}

function areaOfPath(path: string): Area {
  if (path.startsWith('/aylul')) return 'aylul'
  if (path.startsWith('/extensions') || path.startsWith('/capabilities')) return 'capabilities'
  return path.startsWith('/projects') ? 'projects' : 'home'
}

function lastPage(area: Area): string {
  try {
    const path = localStorage.getItem(KEYS[area])
    // An AYLUL conversation lives under its hidden project's address.
    if (path?.startsWith('/') && !path.startsWith('//') &&
      (areaOfPath(path) === area || (area === 'aylul' && path.includes('/threads/')))) return path
  } catch { /* Browser storage is optional. */ }
  return ROOTS[area]
}

/** The part the open page belongs to. A conversation belongs to AYLUL when it runs on it. */
export function useArea(): Area {
  const { pathname, searchStr } = useLocation()
  const threadId = pathname.match(/^\/projects\/[^/]+\/threads\/([^/]+)$/)?.[1]
  const thread = useQuery({ ...threadQuery(threadId ?? ''), enabled: threadId !== undefined })
  const area = thread.data?.harness === 'aylul' ? 'aylul' : areaOfPath(pathname)
  const known = threadId === undefined || thread.data !== undefined
  useEffect(() => {
    if (!known) return
    try { localStorage.setItem(KEYS[area], pathname + (searchStr.includes('settings=') ? '' : searchStr)) }
    catch { /* Browser storage is optional. */ }
  }, [area, known, pathname, searchStr])
  return area
}

/** Going to another part returns to the page last open there; the open part's own button goes to its first page. */
export function useOpenArea(current: Area) {
  const router = useRouter()
  const target = (area: Area) => area === current || area === 'home' ? ROOTS[area] : lastPage(area)
  return {
    href: (area: Area) => router.history.createHref(target(area)),
    open: (area: Area) => { router.history.push(target(area)) },
  }
}
