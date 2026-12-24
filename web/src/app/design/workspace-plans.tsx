import { SkeletonContent } from '@/components/ui/skeleton'
// The project plan list includes unassigned plans, retaining its archive filter.
import { useState } from 'react'
import { Link } from '@tanstack/react-router'
import { useQuery } from '@tanstack/react-query'
import { plansQuery } from '@/api/workflows'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { designMessages } from '../design-messages'
import { planStateText } from './status-text'
export function WorkspacePlans({ projectId }: { projectId: string }) {
  const t = useMessages(designMessages)
  const [archived, setArchived] = useState(false)
  const plans = useQuery(plansQuery(projectId, archived))
  return <section className="space-y-3"><h2>{t('projectPlans')}</h2>
    <p className="text-sm text-muted-foreground">{t('plansHelp')}</p>
    <label className="text-sm"><input type="checkbox" checked={archived} onChange={e => setArchived(e.target.checked)} /> {t('includeArchived')}</label>
    {plans.isPending && <SkeletonContent label={t('loadingPlans')} />}{plans.error && <ErrorLine error={plans.error} />}
    <ul className="space-y-2">{plans.data?.map(p => <li key={p.plan_id} className="rounded border p-3 text-sm">
      <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: p.id }} dir="auto">{p.title}</Link>
      <span className="ms-3 text-muted-foreground">{planStateText(p, t)}{p.plan_state === 'Archived' ? ` · ${t('archived')}` : ''}</span>
    </li>)}</ul>
  </section>
}
