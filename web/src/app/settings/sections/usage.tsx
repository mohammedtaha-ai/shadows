import { tr } from '@/i18n'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { agentsQuery } from '@/api/aylul-profiles'
import { usageQuery } from '@/api/usage'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../../error-line'
import { usageRange, type UsagePeriod } from '../usage-period'
import { UsageReportView } from '../usage-report'

const PERIODS = [['7d', 'settings.last7Days'], ['30d', 'settings.last30Days'], ['month', 'settings.thisMonth']] as const
const capture = (period: UsagePeriod) => ({ period, range: usageRange(period, new Date(Date.now())) })

export function UsageSection() {
  const [selection, setSelection] = useState(() => capture('7d'))
  const [timeZone] = useState(() => Intl.DateTimeFormat().resolvedOptions().timeZone)
  const usage = useQuery(usageQuery(selection.range.from, selection.range.to, timeZone))
  const agents = useQuery(agentsQuery)
  return <div className="space-y-4">
    <div role="group" aria-label={tr('settings.period')} className="inline-flex flex-wrap gap-0.5 rounded-xl border border-border p-0.5">
      {PERIODS.map(([period, label]) => <Button key={period} type="button" size="sm" aria-pressed={selection.period === period}
        variant={selection.period === period ? 'default' : 'ghost'} className="px-3"
        onClick={() => { if (period !== selection.period) setSelection(capture(period)) }}>{tr(label)}</Button>)}
    </div>
    {usage.isPending ? <SkeletonContent label={tr('settings.loadingUsage')} layout="detail" />
      : usage.error ? <div className="space-y-3"><ErrorLine error={usage.error} /><Button type="button" variant="outline" disabled={usage.isFetching} onClick={() => { void usage.refetch() }}>{tr('settings.retry')}</Button></div>
      : usage.data.totals.turns === 0 ? <p className="text-sm">{tr('settings.noUsageInThisPeriod')}</p>
      : <UsageReportView report={usage.data} agents={agents.data?.agents ?? []} />}
    <p className="text-xs text-muted-foreground">{tr('settings.usageCountsTheAssistants')}</p>
  </div>
}
