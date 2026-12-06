import { useQuery } from '@tanstack/react-query'
import type { AnsweredItem, WaitingItem } from '@/api/design'
import { connectionsQuery } from '@/api/external-connections'
import { ApprovedBy } from './approved-by'
import { waitingIdentity, waitingLabel } from './waiting-item'

const outcomes = {
  declined: 'Declined',
  superseded: 'Superseded',
  outdated: 'Outdated — ask its agent to propose again',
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
  const connections = useQuery({ ...connectionsQuery, enabled: answered.some(row => row.item.connection_id != null) })
  if (answered.length === 0) return null
  return <details className="rounded-xl border border-border p-4">
    <summary className="cursor-pointer text-sm font-medium">No longer waiting · {answered.length}</summary>
    <ul className="mt-2 divide-y divide-border">
      {answered.map(({ item, outcome }) => {
        const name = connections.data?.find(connection => connection.id === item.connection_id)?.name
        const itemTitle = title(item)
        return <li key={waitingIdentity(item)} className="space-y-1 py-3 text-sm">
          <p>
            <span className="font-medium">{waitingLabel(item)}</span>
            {itemTitle && <> · <bdi>{itemTitle}</bdi></>}
          </p>
          <p className="text-muted-foreground">From <bdi>{name ?? 'an external agent'}</bdi></p>
          <p className="text-muted-foreground">
            {outcome === 'approved' ? (item.approved_by
              ? <ApprovedBy by={item.approved_by} connectionId={item.connection_id} projectId={projectId} />
              : 'Approved')
              : outcomes[outcome]}
          </p>
        </li>
      })}
    </ul>
  </details>
}
