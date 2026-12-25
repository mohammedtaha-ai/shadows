import { SkeletonContent } from '@/components/ui/skeleton'
import { useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { usageQuery } from '@/api/usage'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../../error-line'
import { codeMessages } from '../code-messages'
import { USAGE_PERIODS, usageRange, type UsagePeriod } from '../usage-period'
import { UsageProjects } from '../usage-projects'
import { UsageTables } from '../usage-tables'

export function UsageSection() {
  const t = useMessages(codeMessages)
  const [selection, setSelection] = useState(() => ({ period: '7d' as UsagePeriod, range: usageRange('7d', new Date(Date.now())) }))
  const usage = useQuery(usageQuery(selection.range.from, selection.range.to))
  return <div className="space-y-5">
    <label className="grid gap-2 text-sm">{t('period')}
      <select aria-label={t('period')} value={selection.period} className="rounded border border-input bg-background p-2" onChange={event => {
        const period = event.target.value as UsagePeriod
        setSelection({ period, range: usageRange(period, new Date(Date.now())) })
      }}>
        {USAGE_PERIODS.map(period => <option key={period.value} value={period.value}>{t(period.key)}</option>)}
      </select>
    </label>
    {usage.isPending && <SkeletonContent label={t('loadingUsage')} layout="detail" />}
    {usage.error && <ErrorLine error={usage.error} onRetry={() => { void usage.refetch() }} />}
    {usage.data && <>
      <p className="text-xs text-muted-foreground">{t('reportedOnly')}</p>
      <UsageProjects turns={usage.data.project_turns} />
      {/* AYLUL's agents run on a provider's key, not in a project, so they are in no total above. */}
      <section aria-labelledby="usage-aylul" className="space-y-4 border-t border-border pt-5">
        <h3 id="usage-aylul" className="text-sm font-medium">{t('usageAylul')}</h3>
        {usage.data.by_provider.length === 0 && usage.data.by_model.length === 0
          ? <p className="text-sm">{t('noUsage')}</p> : <UsageTables report={usage.data} />}
      </section>
    </>}
  </div>
}
