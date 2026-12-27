import { tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { ArrowRight } from 'lucide-react'
import { Link } from '@tanstack/react-router'
import { waitingQuery, type WaitingItem } from '@/api/design'
import { ErrorLine } from '../error-line'

export function WaitingLink({ projectId, kind }: {
  projectId: string
  kind: Exclude<WaitingItem['kind'], 'decision'>
}) {
  const waiting = useQuery(waitingQuery(projectId))
  const count = waiting.data?.items.filter(item => item.kind === kind).length ?? 0
  if (waiting.error) return <ErrorLine error={waiting.error} />
  if (count === 0) return null
  return <Link to="/projects/$projectId/waiting" params={{ projectId }}
    className="flex w-fit items-center gap-2 rounded-full border border-warning/40 bg-warning/10 px-3 py-1 text-xs font-medium text-warning outline-none hover:bg-warning/20 focus-visible:ring-3 focus-visible:ring-ring/50">
    {tr('design.waitingForYou', { count })}<ArrowRight aria-hidden className="size-3.5 rtl:rotate-180" />
  </Link>
}
