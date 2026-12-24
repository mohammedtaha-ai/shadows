// One job: the command lines Shadows runs agents on: which are ready, why one is not, and what is left of the account's limits.
import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'
import { Link } from '@tanstack/react-router'
import { cn } from 'cn'
import { harnessesQuery, modeLabel } from '@/api/harnesses'
import { LimitBars } from '@/app/conversation/context-ring'
import { SkeletonContent } from '@/components/ui/skeleton'
import { toLimits } from '@/stream'
import { ErrorLine } from '../../error-line'
import { useMessages } from '@/i18n'
import { settingsMessages } from '../messages'
import { useSettingNames } from '@/app/setting-names'

export function ClisSection() {
  const names = useSettingNames()
  const t = useMessages(settingsMessages)
  const harnesses = useQuery(harnessesQuery)
  const [now] = useState(() => Math.floor(Date.now() / 1000))
  if (harnesses.error !== null) return <ErrorLine error={harnesses.error} onRetry={() => void harnesses.refetch()} />
  if (harnesses.data === undefined) return <SkeletonContent label={t('clisLoading')} />
  return (
    <div className="space-y-4">
      <p className="text-sm text-muted-foreground">{t('clisAbout')}</p>
      <ul className="space-y-3">
        {harnesses.data.filter(harness => harness.kind !== 'aylul').map(harness => (
          <li key={harness.kind} className="space-y-3 rounded-xl border border-border p-4">
            <div className="flex items-center gap-3">
              <h3 className="flex-1 text-sm font-semibold">{harness.label}</h3>
              <span className={cn('rounded-full px-2 py-0.5 text-2xs font-semibold', harness.available ? 'bg-success/15 text-success' : 'bg-warning/15 text-warning')}>
                {harness.available ? t('cliReady') : t('cliNotReady')}
              </span>
            </div>
            {harness.reason !== null && <p dir="auto" className="text-start text-sm text-muted-foreground">{harness.reason}</p>}
            {harness.initial_mode !== null && <p className="text-xs text-muted-foreground">{t('cliStartsIn', { mode: names.name('mode', harness.initial_mode, modeLabel(harness, harness.initial_mode)) })}</p>}
            {harness.limits !== null && <LimitBars limits={toLimits(harness.limits)} now={now} />}
            {(harness.kind === 'claude-code' || harness.kind === 'codex') && <Link to="/extensions" search={{ cli: harness.kind }}
              className="inline-block text-xs font-medium text-accent-line hover:underline">{t('cliExtensions')}</Link>}
          </li>
        ))}
      </ul>
    </div>
  )
}
