// One job: the line a conversation keeps of an approved plan version, in the page's words.
import { useQuery } from '@tanstack/react-query'
import type { ThreadEntry } from '@/api/threads'
import { planQuery } from '@/api/workflows'
import { useMessages } from '@/i18n'
import { conversationMessages } from './conversation-messages'
import { planRefs } from './plan-refs'

/** The entry names the plan and who approved it; the version is the plan's own, left out until it is read. */
function Approved({ workflowId, byPlanner }: { workflowId: string; byPlanner: boolean }) {
  const t = useMessages(conversationMessages)
  const plan = useQuery(planQuery(workflowId)).data
  return <span>{t(byPlanner ? 'planApprovedByPlanner' : 'planApproved')}{plan !== undefined && <> · {t('versionOf', { version: plan.version })}</>}</span>
}

export function PlanApprovedLine({ entry }: { entry: ThreadEntry }) {
  const { workflowId } = planRefs(entry)
  // Without its plan the entry still says what it was.
  return workflowId === null ? <span dir="auto">{entry.body}</span>
    : <Approved workflowId={workflowId} byPlanner={entry.author.kind !== 'User'} />
}
