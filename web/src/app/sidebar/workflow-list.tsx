import { useMessages } from '@/i18n'
import { sidebarMessages } from './messages'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { ChevronDown, ChevronRight, Map, Workflow } from 'lucide-react'
import { useState } from 'react'
import type { PlanListing } from '@/api/workflows'
import { plansQuery } from '@/api/workflows'
import { useProjectEvents } from '@/stream'
import { ErrorLine } from '../error-line'
import { SkeletonContent } from '@/components/ui/skeleton'

export function WorkflowList({ projectId, selected }: { projectId: string; selected?: string }) {
  const t = useMessages(sidebarMessages)
  useProjectEvents(projectId)
  const { data: plans, error, isPending } = useQuery(plansQuery(projectId, true))
  const [showArchived, setShowArchived] = useState(false)

  const activePlans = plans?.filter((p) => p.plan_state === 'Active') ?? []
  const archivedPlans = plans?.filter((p) => p.plan_state === 'Archived') ?? []

  return (
    <div className="mt-1 mb-1.5 ms-4 border-s border-sidebar-border ps-2">
      <p className="px-2 pt-1 pb-0.5 text-[11px] tracking-wide text-faint-foreground uppercase">
        {t('workflows')}
      </p>
      <Link to="/projects/$projectId/map" params={{ projectId }} activeProps={{ 'aria-current': 'page' }}
        className="flex items-center gap-2 rounded-md px-2 py-1 text-xs text-muted-foreground hover:bg-sidebar-accent/50">
        <Map className="size-3.5" aria-hidden />{t('map')}
      </Link>
      {error !== null && (
        <div className="px-2 py-1">
          <ErrorLine error={error} />
        </div>
      )}
      {isPending && <SkeletonContent label={t('loadFlows')} className="px-2" />}
      {plans !== undefined && plans.length === 0 && (
        <p className="px-2 py-1 text-xs text-faint-foreground">
          {t('noPlans')}
        </p>
      )}
      <ul className="space-y-0.5">
        {activePlans.map((plan) => (
          <PlanRow key={plan.id} plan={plan} projectId={projectId} selected={selected} />
        ))}
      </ul>
      {archivedPlans.length > 0 && (
        <div className="pt-1">
          <button
            type="button"
            onClick={() => setShowArchived((v) => !v)}
            aria-expanded={showArchived}
            className="flex w-full items-center gap-1.5 rounded-md px-2 py-1 text-xs text-faint-foreground transition-colors hover:bg-sidebar-accent/40 hover:text-sidebar-foreground"
          >
            {showArchived ? (
              <ChevronDown className="size-3 shrink-0 transition-transform duration-150" aria-hidden />
            ) : (
              <ChevronRight className="rtl:-scale-x-100 size-3 shrink-0 transition-transform duration-150" aria-hidden />
            )}
            <span>{t('archived', { count: archivedPlans.length })}</span>
          </button>
          {showArchived && (
            <ul className="mt-0.5 space-y-0.5">
              {archivedPlans.map((plan) => (
                <PlanRow key={plan.id} plan={plan} projectId={projectId} selected={selected} />
              ))}
            </ul>
          )}
        </div>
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
        className={`group flex items-center gap-2 rounded-e-md border-s-2 px-2 py-1 text-sm transition-all duration-150 ${
          isSelected
            ? 'border-accent-line bg-secondary/80 font-medium text-secondary-foreground shadow-xs'
            : 'border-transparent text-muted-foreground hover:bg-sidebar-accent/50 hover:text-sidebar-foreground'
        }`}
      >
        <Workflow
          className={`size-3.5 shrink-0 transition-colors ${
            isSelected ? 'text-accent-line' : 'group-hover:text-sidebar-foreground'
          }`}
          aria-hidden
        />
        <span dir="auto" className="min-w-0 flex-1 truncate text-start">
          {plan.title}
        </span>
        <span className="shrink-0 text-[11px] text-faint-foreground">{t(plan.state === 'Frozen' ? 'approved' : 'draft', { version: plan.version })}</span>
      </Link>
    </li>
  )
}
