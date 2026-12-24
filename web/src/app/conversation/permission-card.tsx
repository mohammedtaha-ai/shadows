import { useQuery } from '@tanstack/react-query'
import { waitingPermissionsQuery } from '@/api/permissions'
import type { ThreadEntry } from '@/api/threads'
import { useProjectEvents } from '@/stream'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { conversationMessages } from './conversation-messages'
import { matchingPermission } from './activity-visual'
import { PermissionAnswer } from './permission-answer'

export function PermissionCard({ entry, projectId }: { entry: ThreadEntry; projectId: string }) {
  const t = useMessages(conversationMessages)
  const requestId = typeof entry.card?.request_id === 'string' ? entry.card.request_id : null
  useProjectEvents(projectId)
  const waiting = useQuery({ ...waitingPermissionsQuery, enabled: requestId !== null })
  const request = waiting.error === null && waiting.data !== undefined ? matchingPermission(entry, waiting.data) : undefined
  return (
    // Focusable, for a link that lands on this request.
    <section aria-label={t('permissionRequest')} tabIndex={-1} data-permission-request
      className="surface-glow space-y-3 rounded-lg p-4 outline-none focus:ring-2 focus:ring-ring/60">
      <PermissionAnswer key={requestId} request={request}>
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
