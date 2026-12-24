import type { AnsweredItem, WaitingItem } from '@/api/design'
import { useMessages } from '@/i18n'
import { ApprovedBy } from './approved-by'
import { designMessages } from '../design-messages'
import { ConnectionName, ProposedBy } from './proposed-by'
import { waitingIdentity, waitingLabel, type Say } from './waiting-item'

function outcomeText(outcome: Exclude<AnsweredItem['outcome'], 'approved'>, item: WaitingItem, t: Say) {
  const planner = item.thread_id != null
  switch (outcome) {
    case 'declined': return t('declined')
    case 'superseded': return t('superseded')
    case 'outdated': return planner ? t('outdatedPlanner') : t('outdatedAgent')
    case 'withdrawn': return planner
      ? t('withdrawnByPlanner')
      : <>{t('withdrawnBy')} <bdi><ConnectionName connectionId={item.connection_id} /></bdi></>
  }
}

function title(item: WaitingItem) {
  switch (item.kind) {
    case 'decision': return item.title
    case 'vision': return item.text ?? item.old_text ?? item.item_id
    case 'map': return item.parts[0]?.content.title ?? item.part_id
    case 'roadmap': return item.outcomes[0]?.content.title ?? item.old?.title
  }
}

export function AnsweredList({ answered, projectId }: { answered: AnsweredItem[]; projectId: string }) {
  const t = useMessages(designMessages)
  if (answered.length === 0) return null
  return <details className="rounded-xl border border-border p-4">
    <summary className="cursor-pointer text-sm font-medium">{t('noLongerWaiting', { count: answered.length })}</summary>
    <ul className="mt-2 divide-y divide-border">
      {answered.map(({ item, outcome }) => {
        const itemTitle = title(item)
        return <li key={waitingIdentity(item)} className="space-y-1 py-3 text-sm">
          <p>
            <span className="font-medium">{waitingLabel(item, t)}</span>
            {itemTitle && <> · <bdi>{itemTitle}</bdi></>}
          </p>
          <ProposedBy item={item} projectId={projectId} />
          <p className="text-muted-foreground">
            {outcome === 'approved' ? (item.approved_by
              ? <ApprovedBy by={item.approved_by} connectionId={item.connection_id} projectId={projectId} />
              : t('approved'))
              : outcomeText(outcome, item, t)}
          </p>
        </li>
      })}
    </ul>
  </details>
}
