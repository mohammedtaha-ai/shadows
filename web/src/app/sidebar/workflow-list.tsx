// One job: a project's plans by name, under the Plan pages.
import { tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { FileCheck2, FilePen } from 'lucide-react'
import type { PlanListing } from '@/api/workflows'
import { plansQuery } from '@/api/workflows'
import { useProjectEvents } from '@/stream'
import { ErrorLine } from '../error-line'
import { SkeletonContent } from '@/components/ui/skeleton'
import { stateLabel } from '@/app/workflows/plan-state'
import { NavFold } from './nav-item'
import { navIcon, navRow } from './nav-row'

export function WorkflowList({ projectId, selected }: { projectId: string; selected?: string }) {
  useProjectEvents(projectId)
  const { data: plans, error, isPending } = useQuery(plansQuery(projectId, true))
  const activePlans = plans?.filter((p) => p.plan_state === 'Active') ?? []
  const archivedPlans = plans?.filter((p) => p.plan_state === 'Archived') ?? []
  const rows = (list: PlanListing[]) => <ul className="space-y-px">
    {list.map(plan => <PlanRow key={plan.id} plan={plan} projectId={projectId} selected={plan.id === selected} />)}
  </ul>

  return (
    <div className="mt-1 border-t border-sidebar-border/60 pt-1">
      {error !== null && <div className="px-2 py-1"><ErrorLine error={error} /></div>}
      {isPending && <SkeletonContent label={tr('shell.loadingPlans')} className="px-2" />}
      {plans !== undefined && plans.length === 0 && (
        <p className="px-2 py-1 text-xs text-faint-foreground">{tr('shell.noPlansYetAskThePlannerFor')}</p>
      )}
      {rows(activePlans)}
      {archivedPlans.length > 0 && <NavFold quiet label={tr('shell.archivedPlans')} count={archivedPlans.length} open={archivedPlans.some(plan => plan.id === selected)}>
        {rows(archivedPlans)}
      </NavFold>}
    </div>
  )
}

function PlanRow({ plan, projectId, selected }: { plan: PlanListing; projectId: string; selected: boolean }) {
  const Icon = plan.state === 'Frozen' ? FileCheck2 : FilePen
  return (
    <li>
      <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: plan.id }} title={`${plan.title} · ${stateLabel(plan)}`}
        aria-current={selected ? 'page' : undefined} className={navRow(selected)}>
        <Icon className={navIcon} aria-hidden />
        <span dir="auto" className="min-w-0 flex-1 truncate text-left">{plan.title}</span>
        <span className="shrink-0 text-2xs text-faint-foreground">{stateLabel(plan)}</span>
      </Link>
    </li>
  )
}
