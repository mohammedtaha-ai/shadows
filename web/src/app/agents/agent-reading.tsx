// One job: the projects an agent may read, each off until the person switches it on.

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useRef } from 'react'
import { assistantToldQuery, chooseReadableProjects, readableProjectsQuery } from '@/api/agent-reading'
import { agentsQuery, providerPresetsQuery, providersQuery } from '@/api/aylul-profiles'
import { type Attempt, attemptFor } from '@/api/command-id'
import { ApiError } from '@/api/error'
import { projectsQuery } from '@/api/projects'
import { writeSaved } from '@/api/saved-answer'
import { SkeletonContent } from '@/components/ui/skeleton'
import { Ltr, useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { providerTitle } from './provider-presets'
import { readingMessages } from './reading-messages'

export function AgentReading({ slug }: { slug: string }) {
  const t = useMessages(readingMessages)
  const client = useQueryClient()
  const projects = useQuery(projectsQuery)
  const chosen = useQuery(readableProjectsQuery(slug))
  const attempt = useRef<Attempt | null>(null)
  const save = useMutation({
    retry: false,
    mutationFn: (choice: { revision: number; projectIds: string[] }) => {
      attempt.current = attemptFor(attempt.current, { slug, ...choice })
      return chooseReadableProjects(slug, choice, attempt.current.commandId)
    },
    onSuccess: async saved => {
      attempt.current = null
      await writeSaved(client, readableProjectsQuery(slug).queryKey, saved)
      // What it is told at an opening says how to read, only while there is something to read.
      void client.invalidateQueries({ queryKey: assistantToldQuery(slug).queryKey })
    },
    // Whatever went wrong, the switches go back to what Core holds, not to what was asked.
    onError: () => client.invalidateQueries({ queryKey: readableProjectsQuery(slug).queryKey }),
  })
  const stale = save.error instanceof ApiError && save.error.problem.kind === 'daemon'
    && save.error.problem.code === 'REVISION_CONFLICT'
  const failed = projects.error ?? chosen.error
  const list = projects.data?.filter(project => !project.assistant)
  const shown = save.isPending ? save.variables.projectIds : chosen.data?.project_ids

  return (
    <section aria-label={t('readTitle')} className="space-y-3">
      <div className="space-y-1">
        <h2 className="text-sm font-medium">{t('readTitle')}</h2>
        <p className="text-xs text-muted-foreground">{t('readWhat')}</p>
        <Leaves slug={slug} />
        <p className="text-xs text-muted-foreground">{t('readTakeBack')}</p>
        <p className="text-xs text-muted-foreground">{t('readInGroup')}</p>
      </div>
      {failed !== null
        ? <ErrorLine error={failed} onRetry={() => { void projects.refetch(); void chosen.refetch() }} />
        : list === undefined || shown === undefined ? <SkeletonContent label={t('readLoading')} />
          : list.length === 0 ? <p className="text-sm text-muted-foreground">{t('readNone')}</p>
            : <ul className="divide-y divide-border rounded-md border border-border">
              {list.map(project => (
                <li key={project.id}>
                  <label className="flex items-center gap-3 px-3 py-2 text-sm">
                    <span className="min-w-0 flex-1 break-words">
                      <bdi>{project.name}</bdi>{' '}
                      <span className="text-xs text-muted-foreground">(<Ltr>{project.slug}</Ltr>)</span>
                    </span>
                    <input type="checkbox" role="switch" className="shrink-0"
                      aria-label={t('readSwitch', { name: project.name })}
                      checked={shown.includes(project.id)} disabled={save.isPending || chosen.isFetching}
                      onChange={event => {
                        if (chosen.data === undefined) return
                        const { project_ids: ids, revision } = chosen.data
                        save.mutate({ revision, projectIds: event.currentTarget.checked
                          ? [...ids, project.id] : ids.filter(id => id !== project.id) })
                      }} />
                  </label>
                </li>
              ))}
            </ul>}
      {save.isPending && <p role="status" className="text-xs text-muted-foreground">{t('readSaving')}</p>}
      {stale ? <p role="alert" className="text-xs text-warning">{t('readStale')}</p>
        : save.error !== null && <ErrorLine error={save.error} />}
    </section>
  )
}

/** Where what it reads goes, by the provider's own name. */
function Leaves({ slug }: { slug: string }) {
  const t = useMessages(readingMessages)
  const agent = useQuery(agentsQuery).data?.agents.find(agent => agent.slug === slug)
  const provider = useQuery(providersQuery).data?.find(provider => provider.slug === agent?.provider)
  const presets = useQuery(providerPresetsQuery).data
  return <p className="text-xs font-medium">
    {provider === undefined ? t('readLeavesUnknown') : t('readLeaves', { provider: providerTitle(provider, presets ?? []) })}
  </p>
}
