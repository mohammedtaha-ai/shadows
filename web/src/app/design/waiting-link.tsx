import { useQuery } from '@tanstack/react-query'
import { ArrowRight } from 'lucide-react'
import { Link } from '@tanstack/react-router'
import { waitingQuery, type WaitingItem } from '@/api/design'
import { useMessages } from '@/i18n'
import { designMessages } from '../design-messages'
import { ReadLine } from '../read-line'

export function WaitingLink({ projectId, kind }: {
  projectId: string
  kind: Exclude<WaitingItem['kind'], 'decision'>
}) {
  const t = useMessages(designMessages)
  const waiting = useQuery(waitingQuery(projectId))
  const count = waiting.data?.items.filter(item => item.kind === kind).length ?? 0
  const unread = <ReadLine read={waiting} unread={t('proposalsUnread')} />
  if (count === 0) return unread
  return <>{unread}<Link to="/projects/$projectId/waiting" params={{ projectId }}
    className="flex w-fit items-center gap-2 rounded-full border border-warning/40 bg-warning/10 px-3 py-1 text-xs font-medium text-warning outline-none hover:bg-warning/20 focus-visible:ring-3 focus-visible:ring-ring/50">
    {t('waitingCount', { count })}<ArrowRight aria-hidden className="size-3.5 rtl:rotate-180" />
  </Link></>
}
