// One job: where the agent of one attempt writes, above that agent's own conversation.

import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { attemptBriefQuery, contextNotRecorded } from '@/api/runs'
import { useMessages } from '@/i18n'
import { ReadLine } from '../read-line'
import { WhereLine } from './where-line'
import { whereMessages } from './where-messages'

export function RunWhere({ projectId, attemptId }: { projectId: string; attemptId: string }) {
  const t = useMessages(whereMessages)
  const read = useQuery(attemptBriefQuery(attemptId))
  const attempt = read.data?.attempt
  // One from before this was recorded: its row says nothing of where it wrote, and asking again changes nothing.
  if (contextNotRecorded(read.error)) return null
  return (
    <div className="border-b border-border px-6 py-2">
      {attempt === undefined ? <ReadLine read={read} reading={t('reading')} unread={t('unread')} narrow />
        : <WhereLine projectId={projectId} where={{ mode: attempt.mode, from: attempt.mode_from }}>
          {attempt.workspace_id !== null && <Link to="/projects/$projectId/works/$workId" params={{ projectId, workId: attempt.workspace_id }}
            className="rounded-sm underline underline-offset-2 outline-none hover:no-underline focus-visible:ring-2 focus-visible:ring-ring">{t(attempt.state === 'committed' ? 'review' : 'openWork')}</Link>}
        </WhereLine>}
    </div>
  )
}
