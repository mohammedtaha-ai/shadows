import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { useEffect, useRef } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import { agentSetupQuery, saveAgentSetupAnswer, setAgentSetup, type AgentSetupAction } from '@/api/projects'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'

export function AgentSetup({ projectId, focused }: { projectId: string; focused: boolean }) {
  const client = useQueryClient()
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
  })

  const status = setup.data?.status
  return (
    <section ref={panel} tabIndex={-1} aria-labelledby="claude-designer-setup" className="surface-panel space-y-3 rounded-lg p-4">
      <h2 id="claude-designer-setup" className="text-sm font-medium">Claude UI/UX designer</h2>
      {status === 'installed' && (
        <p className="text-xs text-muted-foreground">
          Claude designs with this project&apos;s agent. Codex is available independently.
        </p>
      )}
      {status !== undefined && status !== 'installed' && (
        <p className="text-xs text-muted-foreground">
          Install the project agent to design with Claude. You can set it up later. Codex is available independently.
        </p>
      )}
      {setup.isPending && <SkeletonContent label="Checking the Claude project agent…" />}
      {setup.error && <ErrorLine error={setup.error} />}
      {status === 'conflict' && (
        <p className="text-sm" role="status">
          Shadows could not use the existing agent path <code>{setup.data?.path}</code>. Check that path before retrying.
        </p>
      )}
      {status === 'installed' && <p className="text-sm" role="status">Claude designer agent installed</p>}
      {status === 'skipped' && <p className="text-sm" role="status">Setup skipped</p>}
      {decision.error && <ErrorLine error={decision.error} />}
      <div className="flex flex-wrap gap-2">
        {status && status !== 'installed' && (
          <Button type="button" size="sm" disabled={decision.isPending} onClick={() => decision.mutate('install')}>
            Install agent
          </Button>
        )}
        {status && status !== 'skipped' && status !== 'installed' && (
          <Button type="button" size="sm" variant="outline" disabled={decision.isPending} onClick={() => decision.mutate('skip')}>
            Skip
          </Button>
        )}
        {focused && (status === 'installed' || status === 'skipped' || setup.error) && (
          <Button type="button" size="sm" variant="outline" onClick={() => { void openProject() }}>
            Open project
          </Button>
        )}
        {setup.error && (
          <Button type="button" size="sm" variant="outline" onClick={() => { void setup.refetch() }}>
            Retry setup check
          </Button>
        )}
      </div>
    </section>
  )
}
