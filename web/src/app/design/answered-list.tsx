import { Rich, tr } from '@/i18n'
import type { AnsweredItem, WaitingProposal } from '@/api/design'
import { ApprovedBy } from './approved-by'
import { ConnectionName, ProposedBy } from './proposed-by'
import { isProposal, waitingIdentity, waitingLabel } from './waiting-item'

function outcomeText(outcome: Exclude<AnsweredItem['outcome'], 'approved'>, item: WaitingProposal) {
  const planner = item.thread_id != null
  switch (outcome) {
    case 'declined': return tr('design.declined')
    case 'superseded': return tr('design.superseded')
    case 'outdated': return planner
      ? tr('design.outdatedAskThePlannerToProposeAgain')
      : tr('design.outdatedAskItsAgentToProposeAgain')
    case 'withdrawn': return planner
      ? tr('design.withdrawnByThePlanner')
      : <><Rich text="design.withdrawnBy" parts={{ bdi: <bdi><ConnectionName connectionId={item.connection_id} /></bdi> }} /></>
  }
}

function title(item: WaitingProposal) {
  switch (item.kind) {
    case 'decision': return item.title
    case 'vision': return item.text ?? item.old_text ?? item.item_id
    case 'map': return item.parts[0]?.content.title ?? item.part_id
    case 'roadmap': return item.outcomes[0]?.content.title ?? item.old?.title
  }
}

type AnsweredProposal = AnsweredItem & { item: WaitingProposal }

export function AnsweredList({ answered: all, projectId }: { answered: AnsweredItem[]; projectId: string }) {
  const answered = all.filter((one): one is AnsweredProposal => isProposal(one.item))
  if (answered.length === 0) return null
  return <details className="rounded-xl border border-border p-4">
    <summary className="cursor-pointer text-sm font-medium">{tr('design.noLongerWaiting', { count: answered.length })}</summary>
    <ul className="mt-2 divide-y divide-border">
      {answered.map(({ item, outcome }) => {
        const itemTitle = title(item)
        return <li key={waitingIdentity(item)} className="space-y-1 py-3 text-sm">
          <p>
            <span className="font-medium">{waitingLabel(item)}</span>
            {itemTitle && <> · <bdi>{itemTitle}</bdi></>}
          </p>
          <ProposedBy item={item} projectId={projectId} />
          <p className="text-muted-foreground">
            {outcome === 'approved' ? (item.approved_by
              ? <ApprovedBy by={item.approved_by} connectionId={item.connection_id} projectId={projectId} />
              : tr('design.approved'))
              : outcomeText(outcome, item)}
          </p>
        </li>
      })}
    </ul>
  </details>
}
