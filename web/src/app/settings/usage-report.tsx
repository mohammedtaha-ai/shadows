// One job: showing Core's usage report: the period's totals, its days and its assistants. Core does the counting and the order.
import { type ReactNode, useState } from 'react'
import { cn } from 'cn'
import { ChevronRight } from 'lucide-react'
import type { Agent } from '@/api/aylul-profiles'
import type { UsageAgent, UsageDay, UsageReport, UsageTotals } from '@/api/usage'
import { Panel } from '@/components/ui/panel'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { formatDate, formatNumber, tr } from '@/i18n'
import { isRtl } from '@/i18n/language'

const allTokens = (t: UsageTotals) => t.tokens_in + t.cache_read + t.cache_write + t.tokens_out
const short = (value: number) => formatNumber(value, { notation: 'compact', maximumFractionDigits: 1 })
/** A large number, short, with the exact one on hover. */
const Amount = ({ value }: { value: number }) => <bdi title={formatNumber(value)}>{short(value)}</bdi>

function money({ amount, currency, estimated }: NonNullable<UsageTotals['cost']>): string {
  // A cost under a cent is not nothing.
  const small = amount > 0 && amount < 0.01 ? { maximumSignificantDigits: 2 } : {}
  const options: Intl.NumberFormatOptions = { style: 'currency', currency, currencyDisplay: 'narrowSymbol', ...small }
  // Arabic writes a dollar as "US$", which a right-to-left line turns into "$US".
  const written = isRtl() ? amount.toLocaleString('en', options) : formatNumber(amount, options)
  return estimated ? tr('settings.approximately', { amount: written }) : written
}

function Card({ label, value, note }: { label: string; value: ReactNode; note?: ReactNode }) {
  return <Panel size="sm" className="flex min-w-0 flex-col gap-1">
    <h3 className="text-xs text-muted-foreground">{label}</h3>
    <p className="text-2xl font-semibold tracking-tight tabular-nums">{value}</p>
    {note && <p className="text-2xs text-muted-foreground">{note}</p>}
  </Panel>
}

function Cards({ totals }: { totals: UsageTotals }) {
  const input = totals.tokens_in + totals.cache_read + totals.cache_write
  const cost = totals.cost
  const costNote = cost == null
    ? tr(totals.turns === totals.turns_without_tokens ? 'settings.noTokensToPrice' : 'settings.priceNotKnown')
    : cost.unpriced_turns > 0 ? tr('settings.turnsNotInTheCost', { count: cost.unpriced_turns })
    : tr(cost.estimated ? 'settings.fromListPrices' : 'settings.asTheProviderReported')
  return <div className="grid grid-cols-2 gap-2 @lg:grid-cols-4">
    <Card label={tr('settings.tokensCard')} value={<Amount value={allTokens(totals)} />}
      note={tr('settings.writtenByTheModel', { amount: short(totals.tokens_out) })} />
    <Card label={tr('settings.turnsCard')} value={<Amount value={totals.turns} />}
      note={totals.turns_without_tokens > 0 && tr('settings.turnsUsedNoTokens', { count: totals.turns_without_tokens })} />
    <Card label={tr('settings.readFromCache')}
      value={input === 0 ? '–' : <bdi title={formatNumber(totals.cache_read)}>{formatNumber(totals.cache_read / input, { style: 'percent', maximumFractionDigits: 0 })}</bdi>}
      note={input > 0 && tr('settings.ofInputCheaper')} />
    <Card label={tr(cost == null || cost.estimated ? 'settings.estimatedCost' : 'settings.cost')}
      value={cost == null ? '–' : <bdi dir="ltr">{money(cost)}</bdi>} note={costNote} />
  </div>
}

// A day is a calendar date already in the asked zone, so it is written in UTC from its own parts and never shifts.
function dayName(date: string): string {
  const [year, month, day] = date.split('-').map(Number)
  return formatDate(Date.UTC(year!, month! - 1, day), { day: 'numeric', month: 'short', timeZone: 'UTC' })
}

function Days({ days }: { days: UsageDay[] }) {
  const max = Math.max(1, ...days.map(day => allTokens(day.totals)))
  const few = days.length <= 7
  // Past a week only some days are named, counted back from the last one so that it is.
  const step = few ? 1 : Math.ceil(days.length / 4)
  return <Panel className="space-y-2">
    <h3 className="text-sm font-medium">{tr('settings.tokensPerDay')}</h3>
    <div>
      <ol className="flex h-28 items-stretch gap-px border-b border-border">
        {days.map(({ date, totals }) => {
          const tokens = allTokens(totals)
          const told = tr('settings.dayTokens', { day: dayName(date), tokens: formatNumber(tokens) })
          return <li key={date} className="min-w-0 flex-1">
            <Tooltip>
              <TooltipTrigger delay={0} aria-label={told}
                className="group flex size-full flex-col items-center justify-end gap-1 rounded-t-md outline-none hover:bg-muted focus-visible:bg-muted focus-visible:ring-2 focus-visible:ring-ring">
                {few && tokens > 0 && <span className="text-2xs whitespace-nowrap text-muted-foreground tabular-nums">{short(tokens)}</span>}
                <span data-bar className={cn('block w-3/5 max-w-4 shrink-0', tokens > 0 ? 'min-h-0.5 rounded-t-sm bg-accent-line group-hover:bg-[var(--nylra-hi)]' : 'h-px bg-faint-foreground')}
                  style={tokens > 0 ? { height: `calc((100% - 1.25rem) * ${tokens / max})` } : undefined} />
              </TooltipTrigger>
              <TooltipContent>{told}</TooltipContent>
            </Tooltip>
          </li>
        })}
      </ol>
      {/* A week's names break onto two lines where a column is narrow; a month's few names stay whole. */}
      <div aria-hidden="true" className="flex min-h-5 gap-px pt-1 text-2xs text-muted-foreground">
        {days.map(({ date }, index) => <span key={date} className={cn('flex min-w-0 flex-1',
          few ? 'justify-center text-center' : cn('whitespace-nowrap', index === days.length - 1 ? 'justify-end' : index === 0 ? 'justify-start' : 'justify-center'))}>
          {(days.length - 1 - index) % step === 0 && <span>{dayName(date)}</span>}
        </span>)}
      </div>
    </div>
  </Panel>
}

const PARTS = [
  { name: 'settings.fromCache', colour: 'bg-accent-line/35', of: (t: UsageTotals) => t.cache_read },
  { name: 'settings.newInput', colour: 'bg-accent-line', of: (t: UsageTotals) => t.tokens_in + t.cache_write },
  { name: 'settings.written', colour: 'bg-[var(--nylra-hi)]', of: (t: UsageTotals) => t.tokens_out },
] as const

const providerName = (model: UsageAgent['models'][number]) => model.label ? `${model.provider_name} (${model.label})` : model.provider_name
function Model({ model }: { model: UsageAgent['models'][number] }) {
  return <bdi dir="ltr" className="break-words">{model.model}, {providerName(model)}</bdi>
}

function Assistant({ agent, name, max }: { agent: UsageAgent; name: string; max: number }) {
  const [open, setOpen] = useState(false)
  const { totals, models } = agent
  const tokens = allTokens(totals)
  const [only] = models
  return <li className="space-y-2 border-t border-border py-3 first:border-t-0 first:pt-1 last:pb-0">
    <div className="flex items-baseline gap-3">
      <div className="flex min-w-0 flex-1 flex-wrap items-baseline gap-x-2 gap-y-1">
        <h4 className="font-medium"><bdi>{name}</bdi></h4>
        {models.length > 1
          ? <button type="button" aria-expanded={open} onClick={() => setOpen(!open)}
            className="flex items-center gap-0.5 self-center rounded text-xs text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring">
            {tr('settings.modelsCount', { count: models.length })}<ChevronRight aria-hidden="true" className={cn('size-3.5', open && '!rotate-90')} />
          </button>
          : only && <span className="min-w-0 text-xs text-muted-foreground"><Model model={only} /></span>}
      </div>
      {tokens > 0 && <span className="shrink-0 font-semibold tabular-nums"><Amount value={tokens} /></span>}
    </div>
    {open && <ul className="space-y-1 border-s-2 border-border ps-3 text-xs text-muted-foreground">
      {models.map(model => <li key={JSON.stringify([model.provider_slug, model.model])} className="flex items-baseline justify-between gap-3">
        <span className="min-w-0"><Model model={model} /></span>
        <span className="shrink-0 tabular-nums">{allTokens(model.totals) > 0 ? <Amount value={allTokens(model.totals)} /> : tr('settings.noTokensReported')}</span>
      </li>)}
    </ul>}
    {tokens > 0 ? <>
      <div aria-hidden="true" className="h-2 overflow-hidden rounded-full bg-muted">
        <div data-bar className="flex h-full gap-px overflow-hidden rounded-full" style={{ width: `${100 * tokens / max}%` }}>
          {PARTS.map(part => part.of(totals) > 0 && <span key={part.name} className={cn('min-w-0.5', part.colour)} style={{ flexGrow: part.of(totals), flexBasis: 0 }} />)}
        </div>
      </div>
      <ul className="flex flex-wrap gap-x-4 gap-y-1 text-2xs text-muted-foreground">
        {PARTS.map(part => <li key={part.name} className="flex items-center gap-1.5">
          <span aria-hidden="true" className={cn('size-2 rounded-full', part.colour)} />{tr(part.name)}
          <span className="text-foreground tabular-nums"><Amount value={part.of(totals)} /></span>
        </li>)}
      </ul>
      <p className="flex flex-wrap gap-x-4 text-xs text-muted-foreground">
        <span>{tr('settings.turnsCount', { count: totals.turns })}</span>
        <span>{totals.cost == null ? tr('settings.priceNotKnown') : <bdi dir="ltr">{money(totals.cost)}</bdi>}</span>
        {totals.cost != null && totals.cost.unpriced_turns > 0 && <span>{tr('settings.turnsNotPriced', { count: totals.cost.unpriced_turns })}</span>}
      </p>
    </> : <p className="text-xs text-muted-foreground">{tr('settings.turnsNoTokensReported', { count: totals.turns })}</p>}
  </li>
}

export function UsageReportView({ report, agents }: { report: UsageReport; agents: readonly Agent[] }) {
  const max = Math.max(1, ...report.agents.map(agent => allTokens(agent.totals)))
  return <div className="@container space-y-3 text-sm">
    <Cards totals={report.totals} />
    <Days days={report.days} />
    <Panel>
      <h3 className="mb-2 text-sm font-medium">{tr('settings.byAssistant')}</h3>
      <ul>{report.agents.map(agent => <Assistant key={agent.agent_slug} agent={agent} max={max}
        name={agents.find(known => known.slug === agent.agent_slug && !known.deleted)?.name ?? agent.agent_slug} />)}</ul>
    </Panel>
  </div>
}
