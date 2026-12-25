// One job: the projects as cards, what needs the person first and the quiet ones apart.
import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'
import type { Project } from '@/api/projects'
import { recentQuery, type Recent } from '@/api/recent'
import { type Standing, standingQuery } from '@/api/standing'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { type Day, dayOf } from './feed'
import { looks, sinceOf } from './last-look'
import { ProjectCard } from './project-card'
import { Nothing } from './section'
import { whereMessages } from './where-messages'

/** Work older than this leaves a project quiet. */
const QUIET_AFTER = 14 * 24 * 60 * 60

type Shown = 'all' | 'active' | 'quiet'

/** Only a project that was read whole can be called quiet. */
function isQuiet(project: Project, day: Day | undefined, recent: Recent | undefined): boolean {
  const row = recent?.projects.find(one => one.project_id === project.id)
  if (day === undefined || recent === undefined || row === undefined) return false
  if (day.unread.length > 0 || [...recent.unread, ...row.unread].some(({ part }) => part === 'activity' || part === 'turns')) return false
  if (day.waiting.length + day.stopped.length + day.working.length > 0) return false
  return (row.last_at ?? Date.parse(project.created_at) / 1000) < recent.read_at - QUIET_AFTER
}

const needs = (day: Day | undefined): number => day === undefined ? 2 : day.waiting.length > 0 ? 0 : day.stopped.length > 0 ? 1 : 2

export function ProjectCards({ projects }: { projects: readonly Project[] }) {
  const t = useMessages(whereMessages)
  const standing: Standing | undefined = useQuery(standingQuery).data
  // What each project holds that its page has not shown yet.
  const [seen] = useState(looks)
  const recent = useQuery(recentQuery(sinceOf(seen)))
  const [shown, setShown] = useState<Shown>('all')
  // Ordered by the first reading's times: a card does not leave from under the pointer with every turn.
  const [first, setFirst] = useState(recent.data)
  if (first === undefined && recent.data !== undefined) setFirst(recent.data)
  const lastAt = new Map(first?.projects.map(row => [row.project_id, row.last_at ?? 0]))
  const all = projects.map((project) => {
    const day = standing && dayOf(standing, project.id)
    return { project, needs: needs(day), quiet: isQuiet(project, day, recent.data) }
  }).sort((a, b) => a.needs - b.needs || (lastAt.get(b.project.id) ?? 0) - (lastAt.get(a.project.id) ?? 0))
  const quiet = all.filter(one => one.quiet).length
  const counts: Record<Shown, number> = { all: all.length, active: all.length - quiet, quiet }
  const drawn = all.filter(one => shown === 'all' || one.quiet === (shown === 'quiet'))
  return (
    <div className="space-y-3">
      {(quiet > 0 || shown !== 'all') && (
        <div className="space-y-1">
          <div role="group" aria-label={t('filter')} className="flex flex-wrap gap-1">
            {(['all', 'active', 'quiet'] as const).map(name => (
              <Button key={name} size="sm" variant={shown === name ? 'secondary' : 'ghost'} aria-pressed={shown === name} onClick={() => setShown(name)}>
                {t(name)}<span className="text-xs text-muted-foreground tabular-nums">{counts[name]}</span>
              </Button>
            ))}
          </div>
          <p className="text-xs text-muted-foreground">{t('quietMeans')}</p>
        </div>
      )}
      {drawn.length === 0 && shown !== 'all' && <Nothing>{t(shown === 'quiet' ? 'noneQuiet' : 'noneActive')}</Nothing>}
      <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
        {drawn.map(({ project }) => <ProjectCard key={project.id} project={project} recent={recent} seen={seen.find(([id]) => id === project.id)?.[1]} />)}
      </div>
    </div>
  )
}
