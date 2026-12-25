// One job: a project's plans in the sidebar, the archived ones folded away.

import { cn } from 'cn'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { ChevronRight, Map, Workflow } from 'lucide-react'
import { useState } from 'react'
import type { PlanListing } from '@/api/workflows'
import { plansQuery } from '@/api/workflows'
import { UnreadLine } from '@/app/home'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { sidebarMessages } from './messages'
import { listRow } from './row-style'

export function WorkflowList({ projectId, selected }: { projectId: string; selected?: string }) {
  const t = useMessages(sidebarMessages)
  const list = useQuery(plansQuery(projectId, true))
  const { data: plans, error, isPending } = list
  const [showArchived, setShowArchived] = useState(false)

  const activePlans = plans?.filter((p) => p.plan_state === 'Active') ?? []
  const archivedPlans = plans?.filter((p) => p.plan_state === 'Archived') ?? []

  return (
    <div className="space-y-0.5">
      <Link to="/projects/$projectId/map" params={{ projectId }} className={listRow(false)} activeProps={{ 'aria-current': 'page', className: listRow(true) }}>
        <Map className="size-4 text-muted-foreground" aria-hidden />{t('map')}
      </Link>
      <p className="px-2.5 pt-1.5 pb-0.5 text-xs text-muted-foreground">{t('workflows')}</p>
      {error !== null && (
        <div className="px-2.5 py-1">
          <UnreadLine reads={[list]} />
        </div>
      )}
      {isPending && <SkeletonContent label={t('loadFlows')} className="px-2.5" />}
      {plans !== undefined && plans.length === 0 && (
        <p className="px-2.5 py-1 text-xs text-faint-foreground">
          {t('noPlans')}
        </p>
      )}
      <ul className="space-y-0.5">
        {activePlans.map((plan) => (
          <PlanRow key={plan.id} plan={plan} projectId={projectId} selected={selected} />
        ))}
      </ul>
      {archivedPlans.length > 0 && (
        <>
          <button
            type="button"
            onClick={() => setShowArchived((v) => !v)}
            aria-expanded={showArchived}
            className={cn(listRow(false), 'text-xs text-muted-foreground')}
          >
            <span>{t('archived', { count: archivedPlans.length })}</span>
            <ChevronRight aria-hidden className={cn('size-3 transition-transform duration-150 motion-reduce:transition-none', showArchived ? 'rotate-90' : 'rtl:-scale-x-100')} />
          </button>
          {showArchived && (
            <ul className="space-y-0.5">
              {archivedPlans.map((plan) => (
                <PlanRow key={plan.id} plan={plan} projectId={projectId} selected={selected} />
              ))}
            </ul>
          )}
        </>
      )}
    </div>
  )
}

function PlanRow({
  plan,
  projectId,
  selected,
}: {
  plan: PlanListing
  projectId: string
  selected?: string
}) {
  const t = useMessages(sidebarMessages)
  const isSelected = plan.id === selected
  return (
    <li>
      <Link
        to="/projects/$projectId/workflows/$workflowId"
        params={{ projectId, workflowId: plan.id }}
        aria-current={isSelected ? 'page' : undefined}
        className={listRow(isSelected)}
      >
        <Workflow className="size-4 text-muted-foreground" aria-hidden />
        <span dir="auto" className="min-w-0 flex-1 truncate text-start">
          {plan.title}
        </span>
        <span className="shrink-0 text-2xs text-muted-foreground">{t(plan.state === 'Frozen' ? 'approved' : 'draft', { version: plan.version })}</span>
      </Link>
    </li>
  )
}
