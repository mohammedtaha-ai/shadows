import { useQuery } from '@tanstack/react-query'
import { agentsQuery } from '@/api/aylul-profiles'
import { conversationRolesQuery, roleAppearance } from '@/api/conversation-roles'
import { waitingPermissionsQuery, type WaitingPermission } from '@/api/permissions'
import { threadsQuery, type ThreadEntry } from '@/api/threads'
import { useProjectEvents } from '@/stream'
import { useMessages } from '@/i18n'
import { useSettingNames } from '@/app/setting-names'
import { ErrorLine } from '../error-line'
import { conversationMessages } from './conversation-messages'
import { matchingPermission } from './activity-visual'
import { PermissionAnswer } from './permission-answer'

/** Core's name for every session that is not an AYLUL agent's, whatever its role. */
const NO_AGENT = 'Planner'

/** Who asks, named as the page's header names them; Core's own word until that is known. */
function useAsker(request: WaitingPermission | undefined, projectId: string): string | undefined {
  const names = useSettingNames()
  const ofProject = request?.agent === NO_AGENT
  const agents = useQuery({ ...agentsQuery, enabled: request !== undefined && !ofProject })
  const threads = useQuery({ ...threadsQuery(projectId), enabled: ofProject })
  const roles = useQuery({ ...conversationRolesQuery(projectId), enabled: ofProject })
  if (request === undefined) return undefined
  if (!ofProject) return agents.data?.agents.find(agent => agent.slug === request.agent)?.name ?? request.agent
  const role = threads.data?.find(thread => thread.id === request.thread_id)?.agent_role ?? 'planner'
  return names.name('role', role, roleAppearance(roles.data, role, request.agent).label)
}

export function PermissionCard({ entry, projectId }: { entry: ThreadEntry; projectId: string }) {
  const t = useMessages(conversationMessages)
  const requestId = typeof entry.card?.request_id === 'string' ? entry.card.request_id : null
  useProjectEvents(projectId)
  const waiting = useQuery({ ...waitingPermissionsQuery, enabled: requestId !== null })
  const request = waiting.error === null && waiting.data !== undefined ? matchingPermission(entry, waiting.data) : undefined
  const agent = useAsker(request, projectId)
  return (
    // Focusable, for a link that lands on this request.
    <section aria-label={t('permissionRequest')} tabIndex={-1} data-permission-request
      className="surface-glow space-y-3 rounded-lg p-4 outline-none focus:ring-2 focus:ring-ring/60">
      <PermissionAnswer key={requestId} request={request} agent={agent}>
        <p dir="auto" className="text-sm font-medium whitespace-pre-wrap">{entry.body}</p>
        {waiting.isPending && requestId !== null && (
          <p role="status" className="text-xs text-muted-foreground">{t('checkingRequest')}</p>
        )}
        {!request && waiting.isSuccess && (
          <p className="text-xs text-muted-foreground">{t('requestGone')}</p>
        )}
        {waiting.error && <ErrorLine error={waiting.error} onRetry={waiting.isFetching ? undefined : () => void waiting.refetch()} />}
      </PermissionAnswer>
    </section>
  )
}
