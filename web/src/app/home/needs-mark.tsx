// One job: the count of what waits as a small mark that never passes an unfinished or failed read off as nothing.
import { CircleAlert } from 'lucide-react'
import { useMessages } from '@/i18n'
import { homeMessages } from '../home-messages'

export function NeedsMark({ count, pending, error }: { count: number; pending: boolean; error: Error | null }) {
  const t = useMessages(homeMessages)
  if (error !== null) {
    return (
      <span className="ms-auto inline-flex items-center gap-1 text-xs text-warning" title={t('needsUnread')}>
        {count > 0 && <span className="tabular-nums">{count}</span>}
        <CircleAlert aria-hidden className="size-3.5" /><span className="sr-only">{t('needsUnread')}</span>
      </span>
    )
  }
  if (pending) {
    return (
      <span className="ms-auto text-xs text-muted-foreground" title={t('readingWaiting')}>
        {count > 0 && <span className="tabular-nums text-warning">{count}</span>}
        <span aria-hidden>…</span><span className="sr-only">{t('readingWaiting')}</span>
      </span>
    )
  }
  return count > 0 ? <span className="ms-auto text-xs tabular-nums text-warning">{count}</span> : null
}
