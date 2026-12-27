// One job: every plan of the project at its latest version, archived ones on request.
import { Rich, tr } from '@/i18n'
import { useState } from 'react'
import { Link } from '@tanstack/react-router'
import { useQuery } from '@tanstack/react-query'
import { Workflow } from 'lucide-react'
import { plansQuery } from '@/api/workflows'
import { Nothing, Rows, rowClass } from '@/app/home/section'
import { PlanProgressBar } from '@/app/project/plan-progress'
import { stateLabel } from '@/app/workflows/plan-state'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'

export function WorkspacePlans({ projectId }: { projectId: string }) {
  const [archived, setArchived] = useState(false)
  const plans = useQuery(plansQuery(projectId, archived))
  return <div className="space-y-3">
    <label className="flex items-center gap-2 text-sm text-muted-foreground"><Rich text="design.includeArchived" parts={{ input: <input type="checkbox" checked={archived} onChange={e => setArchived(e.target.checked)} /> }} /></label>
    {plans.isPending && <SkeletonContent label={tr('design.loadingPlans')} />}{plans.error && <ErrorLine error={plans.error} />}
    {plans.data?.length === 0 && <Nothing>{tr('design.noPlansYetAskThePlannerFor')}</Nothing>}
    {plans.data !== undefined && plans.data.length > 0 && <Rows>{plans.data.map(p => <li key={p.plan_id}>
      <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: p.id }} className={rowClass}>
        <Workflow aria-hidden className="size-4 shrink-0 text-muted-foreground" />
        <span className="min-w-0 flex-1">
          <span dir="auto" className="block truncate text-left text-sm font-medium">{p.title}</span>
          <span className="block text-xs text-muted-foreground">{stateLabel(p)}{p.plan_state === 'Archived' ? ` · ${tr('design.planArchived')}` : ''}</span>
        </span>
        <PlanProgressBar plan={p} />
      </Link>
    </li>)}</Rows>}
  </div>
}
