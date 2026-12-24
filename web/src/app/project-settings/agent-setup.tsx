import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { useEffect, useRef, useState } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import { agentSetupQuery, saveAgentSetupAnswer, setAgentSetup, type AgentSetupAction } from '@/api/projects'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { useMessages } from '@/i18n'
import { projectSettingsMessages } from './messages'

export function AgentSetup({ projectId, focused }: { projectId: string; focused: boolean }) {
  const client = useQueryClient()
  const t = useMessages(projectSettingsMessages)
  const navigate = useNavigate()
  const panel = useRef<HTMLElement>(null)
  const attempt = useRef<Attempt | null>(null)
  const setup = useQuery(agentSetupQuery(projectId))
  const openProject = () => navigate({ to: '/projects/$projectId/new', params: { projectId } })

  useEffect(() => {
    if (focused) panel.current?.focus()
  }, [focused])

  const decision = useMutation({
    mutationFn: (action: AgentSetupAction) => {
      attempt.current = attemptFor(attempt.current, { action })
      return setAgentSetup(projectId, attempt.current.commandId, action)
    },
    onSuccess: async saved => {
      attempt.current = null
      await saveAgentSetupAnswer(client, projectId, saved)
      if (focused && (saved.status === 'installed' || saved.status === 'skipped')) {
        await openProject()
      }
    },
    // A refused update means the file changed on disk; show what Core finds there now.
    onError: () => { void setup.refetch() },
  })

  const status = setup.data?.status
  // The earlier copy keeps running, so postponing is only this visit's choice:
  // a Skip would record a decision that stops the designer.
  const [later, setLater] = useState(false)
  const runs = status === 'installed' || status === 'update_available'
  return (
    <section ref={panel} tabIndex={-1} aria-labelledby="claude-designer-setup" className="surface-panel space-y-3 rounded-lg p-4">
      <h2 id="claude-designer-setup" className="text-sm font-medium">{t('setupTitle')}</h2>
      {runs && (
        <p className="text-xs text-muted-foreground">
          {t('setupRuns')}
        </p>
      )}
      {status === 'update_available' && !later && (
        <p className="text-sm" role="status">
          {t('setupUpdateAsk')}
        </p>
      )}
      {status === 'update_available' && later && (
        <p className="text-sm" role="status">
          {t('setupUpdateLater')}
        </p>
      )}
      {status !== undefined && !runs && (
        <p className="text-xs text-muted-foreground">
          {t('setupInstallHint')}
        </p>
      )}
      {setup.isPending && <SkeletonContent label={t('setupChecking')} />}
      {setup.error && <ErrorLine error={setup.error} />}
      {status === 'conflict' && (
        <p className="text-sm" role="status">
          {t('setupConflictBefore')}<code dir="ltr">{setup.data?.path}</code>{t('setupConflictAfter')}
        </p>
      )}
      {status === 'installed' && <p className="text-sm" role="status">{t('setupInstalled')}</p>}
      {status === 'skipped' && <p className="text-sm" role="status">{t('setupSkipped')}</p>}
      {decision.error && <ErrorLine error={decision.error} />}
      <div className="flex flex-wrap gap-2">
        {status === 'update_available' && (
          <Button type="button" size="sm" variant={later ? 'outline' : 'default'} disabled={decision.isPending}
            onClick={() => decision.mutate('update')}>
            {t('update')}
          </Button>
        )}
        {status === 'update_available' && !later && (
          <Button type="button" size="sm" variant="outline" disabled={decision.isPending} onClick={() => setLater(true)}>
            {t('later')}
          </Button>
        )}
        {status && !runs && (
          <Button type="button" size="sm" disabled={decision.isPending} onClick={() => decision.mutate('install')}>
            {t('installAgent')}
          </Button>
        )}
        {status && status !== 'skipped' && !runs && (
          <Button type="button" size="sm" variant="outline" disabled={decision.isPending} onClick={() => decision.mutate('skip')}>
            {t('skip')}
          </Button>
        )}
        {focused && (status === 'installed' || status === 'skipped' || setup.error) && (
          <Button type="button" size="sm" variant="outline" onClick={() => { void openProject() }}>
            {t('openProject')}
          </Button>
        )}
        {setup.error && (
          <Button type="button" size="sm" variant="outline" onClick={() => { void setup.refetch() }}>
            {t('retrySetup')}
          </Button>
        )}
      </div>
    </section>
  )
}
