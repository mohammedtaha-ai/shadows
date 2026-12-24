import type { UsageReport, ProviderUsage, ModelUsage } from '@/api/usage'
import { Ltr, useMessages } from '@/i18n'
import { codeMessages } from './code-messages'

const title = (provider: ProviderUsage) => `${provider.provider_name}${provider.label ? ` (${provider.label})` : ''}`
const total = (row: ProviderUsage | ModelUsage) => row.tokens_in + row.tokens_out

function Counts({ row }: { row: ProviderUsage | ModelUsage }) {
  return <>
    <td><Ltr>{row.requests}</Ltr></td><td><Ltr>{row.tokens_in}</Ltr></td><td><Ltr>{row.tokens_out}</Ltr></td><td><Ltr>{total(row)}</Ltr></td>
    <td data-usage-cost>{row.cost == null || row.currency == null ? '–' : <Ltr>{`${row.cost} ${row.currency}`}</Ltr>}</td>
  </>
}
function CountHeaders() {
  const t = useMessages(codeMessages)
  return <>{(['requests', 'tokensIn', 'tokensOut', 'tokensTotal', 'cost'] as const).map(key => <th scope="col" key={key}>{t(key)}</th>)}</>
}

export function UsageTables({ report }: { report: UsageReport }) {
  const t = useMessages(codeMessages)
  const max = report.by_provider.reduce((value, row) => Math.max(value, total(row)), 1)
  const providers = new Map(report.by_provider.map(provider => [provider.provider_slug, title(provider)]))
  return <div className="space-y-6 text-sm [&_caption]:mb-3 [&_caption]:text-start [&_caption]:font-medium [&_th]:px-2 [&_th]:py-2 [&_th]:text-start [&_td]:px-2 [&_td]:py-2">
    <p className="text-xs text-muted-foreground">{t('reportedOnly')}</p>
    <div className="overflow-x-auto"><table className="w-full">
      <caption>{t('byProvider')}</caption><thead><tr><th scope="col">{t('provider')}</th><CountHeaders /><th scope="col">{t('tokensCompared')}</th></tr></thead>
      <tbody>{report.by_provider.map(row => <tr key={row.provider_slug} className="border-t border-border">
        <th scope="row"><Ltr>{title(row)}</Ltr></th><Counts row={row} />
        <td><div role="meter" aria-label={t('tokensFor', { name: title(row) })} aria-valuemin={0} aria-valuemax={max} aria-valuenow={total(row)} aria-valuetext={t('tokensText', { n: total(row) })} className="h-2 min-w-20 overflow-hidden rounded bg-secondary">
          <div className="h-full bg-accent-line" style={{ width: `${100 * total(row) / max}%` }} />
        </div></td>
      </tr>)}</tbody>
    </table></div>
    <div className="overflow-x-auto"><table className="w-full">
      <caption>{t('byModel')}</caption><thead><tr><th scope="col">{t('model')}</th><th scope="col">{t('provider')}</th><CountHeaders /></tr></thead>
      <tbody>{report.by_model.map(row => <tr key={JSON.stringify([row.provider_slug, row.model])} className="border-t border-border">
        <th scope="row"><Ltr>{row.model}</Ltr></th><td><Ltr>{providers.get(row.provider_slug) ?? row.provider_slug}</Ltr></td><Counts row={row} />
      </tr>)}</tbody>
    </table></div>
  </div>
}
