import { tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { waitingPermissionsQuery } from '@/api/permissions'
import type { ThreadEntry } from '@/api/threads'
import { useProjectEvents } from '@/stream'
import { ErrorLine } from '../error-line'
import { matchingPermission } from './activity-visual'
import { PermissionAnswer } from './permission-answer'

export function PermissionCard({ entry, projectId }: { entry: ThreadEntry; projectId: string }) {
  const requestId = typeof entry.card?.request_id === 'string' ? entry.card.request_id : null
  useProjectEvents(projectId)
  const waiting = useQuery({ ...waitingPermissionsQuery, enabled: requestId !== null })
  const request = waiting.error === null && waiting.data !== undefined ? matchingPermission(entry, waiting.data) : undefined
  return (
    <section aria-label={tr('conversation.permissionRequest')} className="surface-glow space-y-3 rounded-lg p-4">
      <PermissionAnswer key={requestId} request={request}>
        <p dir="auto" className="text-sm font-medium break-words whitespace-pre-wrap">{entry.body}</p>
        {waiting.isPending && requestId !== null && (
          <p role="status" className="text-xs text-muted-foreground">{tr('conversation.checkingRequest')}</p>
        )}
        {!request && waiting.isSuccess && (
          <p className="text-xs text-muted-foreground">{tr('conversation.thisRequestIsNoLongerWaiting')}</p>
        )}
        {waiting.error && <ErrorLine error={waiting.error} />}
      </PermissionAnswer>
    </section>
  )
}
