// One job: one visit to a project: what its changes are told from, and when the person has seen them.
import { useQuery } from '@tanstack/react-query'
import { useEffect, useState, useSyncExternalStore } from 'react'
import { type ProjectRecent, type Recent, recentQuery, type RecentPart } from '@/api/recent'
import { lookBefore, sawProject, sinceOf } from './last-look'

/** A page that is only passed through was not looked at. */
const LOOKED = 2_000

/** The parts of what changed that are missing; when each conversation last ran is none of them. */
export const missingChanges = (recent: Recent, row: ProjectRecent): RecentPart[] =>
  [...recent.unread, ...row.unread].map(({ part }) => part).filter(part => part !== 'turns')

function watchPage(told: () => void): () => void {
  document.addEventListener('visibilitychange', told)
  return () => document.removeEventListener('visibilitychange', told)
}
const pageShows = () => document.visibilityState !== 'hidden'

/** The last look moves once everything recorded stood on a page the person could see; never for a hidden
 * tab, nor for an answer that is missing a part. */
export function useVisit(projectId: string) {
  const shows = useSyncExternalStore(watchPage, pageShows)
  const [visit, setVisit] = useState(() => ({ projectId, shows, look: lookBefore(projectId), looked: false }))
  // A tab shown again after a while begins a new visit, as coming to the page does.
  if (visit.projectId !== projectId || visit.shows !== shows) {
    setVisit({ projectId, shows, look: shows || visit.projectId !== projectId ? lookBefore(projectId) : visit.look, looked: false })
  }
  const { look, looked } = visit
  const read = useQuery(recentQuery(look === null ? '' : sinceOf([[projectId, look]])))
  const { data } = read
  const row = data?.projects.find(one => one.project_id === projectId)
  const whole = read.error === null && data !== undefined && row !== undefined && missingChanges(data, row).length === 0
  useEffect(() => {
    if (!shows || !whole || looked) return
    const stayed = setTimeout(() => setVisit(now => ({ ...now, looked: true })), LOOKED)
    return () => clearTimeout(stayed)
  }, [shows, whole, looked, projectId])
  // From then on whatever comes stands in front of the person as it comes.
  useEffect(() => {
    if (looked && whole) sawProject(projectId, data)
  }, [looked, whole, projectId, data])
  return { look, read }
}
