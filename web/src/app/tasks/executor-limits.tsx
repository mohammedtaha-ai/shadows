// One job: what an executor may do on its own, said before the person starts it.

import { Ltr, useMessages } from '@/i18n'
import { executorLimitsMessages } from './executor-limits-messages'

/** The Details tab lists every path. */
const SHOWN = 3

export function ExecutorLimits({ writes }: { writes: readonly string[] }) {
  const t = useMessages(executorLimitsMessages)
  const hidden = writes.length - SHOWN
  return (
    <p className="mt-2 max-w-2xl text-xs break-words text-muted-foreground">
      {t('asksNothing')}{' '}
      {writes.length === 0 ? t('writesNothing') : <>
        {t('writes')}{' '}
        {writes.slice(0, SHOWN).map((path, at) => <span key={path}>{at > 0 && ' · '}<code className="font-mono"><Ltr>{path}</Ltr></code></span>)}
        {hidden > 0 && <> · {t('writesMore', { count: hidden })}</>}. {t('checked')}
      </>}{' '}
      {t('stops')}
    </p>
  )
}
