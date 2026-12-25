// One job: how much is new in a project since its page was last seen, in one line.
import type { Recent } from '@/api/recent'
import { useMessages } from '@/i18n'
import { useClock } from './ago'
import { changesMessages } from './changes-messages'
import type { Look } from './last-look'
import { missingChanges } from './visit'

export function NewSince({ projectId, recent, seen }: { projectId: string; recent: Recent | undefined; seen: Look | undefined }) {
  const t = useMessages(changesMessages)
  const clock = useClock()
  const row = recent?.projects.find(one => one.project_id === projectId)
  // A look past everything recorded was kept under another database.
  if (recent === undefined || row === undefined || seen === undefined || recent.upto < seen.upto) return null
  const { items, more } = row.changes ?? { items: [], more: 0 }
  const whole = missingChanges(recent, row).length === 0
  const n = items.length + more
  return (
    <p className={`text-xs ${n > 0 ? 'text-foreground' : 'text-muted-foreground'}`}>
      {n > 0 ? t(whole && more === 0 ? 'cardNew' : 'cardAtLeast', { n }) : whole ? t('cardNothing', { time: clock(seen.at) }) : t('cardUnread')}
    </p>
  )
}
