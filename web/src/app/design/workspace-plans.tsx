// One job: every plan of the project at its latest version, archived ones on request.
import { useState } from 'react'
import { Link } from '@tanstack/react-router'
import { useQuery } from '@tanstack/react-query'
import { Workflow } from 'lucide-react'
import { plansQuery } from '@/api/workflows'
import { Rows, rowClass } from '@/app/home/section'
import { PlanProgressBar } from '@/app/project/plan-progress'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { designMessages } from '../design-messages'
import { planStateText } from './status-text'

export function WorkspacePlans({ projectId }: { projectId: string }) {
  const t = useMessages(designMessages)
  const [archived, setArchived] = useState(false)
  const plans = useQuery(plansQuery(projectId, archived))
  return <div className="space-y-3">
    <label className="flex items-center gap-2 text-sm text-muted-foreground"><input type="checkbox" checked={archived} onChange={e => setArchived(e.target.checked)} /> {t('includeArchived')}</label>
    {plans.isPending && <SkeletonContent label={t('loadingPlans')} />}{plans.error && <ErrorLine error={plans.error} />}
    {plans.data?.length === 0 && <p className="text-sm text-muted-foreground">{t('noPlansYet')}</p>}
    {plans.data !== undefined && plans.data.length > 0 && <Rows>{plans.data.map(p => <li key={p.plan_id}>
      <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: p.id }} className={rowClass}>
        <Workflow aria-hidden className="size-4 shrink-0 text-muted-foreground" />
        <span className="min-w-0 flex-1">
          <span dir="auto" className="block truncate text-start text-sm font-medium">{p.title}</span>
          <span className="block text-xs text-muted-foreground">{planStateText(p, t)}{p.plan_state === 'Archived' ? ` · ${t('archived')}` : ''}</span>
        </span>
        <PlanProgressBar plan={p} />
      </Link>
    </li>)}</Rows>}
  </div>
}
