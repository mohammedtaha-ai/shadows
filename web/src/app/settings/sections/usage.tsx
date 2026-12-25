import { SkeletonContent } from '@/components/ui/skeleton'
import { useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { usageQuery } from '@/api/usage'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../../error-line'
import { codeMessages } from '../code-messages'
import { USAGE_PERIODS, usageRange, type UsagePeriod } from '../usage-period'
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
    {/* Core records the turns of AYLUL's agents only, so the page says whose numbers these are. */}
    <p className="text-xs text-muted-foreground">{t('usageScope')}</p>
    {usage.isPending && <SkeletonContent label={t('loadingUsage')} layout="detail" />}
    {usage.error && <ErrorLine error={usage.error} onRetry={() => { void usage.refetch() }} />}
    {usage.data && (usage.data.by_provider.length === 0 && usage.data.by_model.length === 0
      ? <p>{t('noUsage')}</p> : <UsageTables report={usage.data} />)}
  </div>
}
