// One job: the checks that did not pass, apart by what became of each: one that never ran did not fail.

import { useMessages } from '@/i18n'
import type { NotPassed } from './combined-run'
import { heldMessages } from './held-messages'
import { PathList } from './name-list'

export function ChecksNotPassed({ checks, not_run = [], proved_nothing = [] }: NotPassed) {
  const t = useMessages(heldMessages)
  const failed = checks.filter(name => !not_run.includes(name) && !proved_nothing.includes(name))
  const groups = [['checksFailed', failed], ['checksNotRun', not_run], ['checksNothing', proved_nothing]] as const
  return groups.map(([label, names]) => names.length > 0 && <div key={label} className="space-y-0.5">
    <p className="text-xs text-muted-foreground">{t(label)}</p>
    <PathList label={t(label)} paths={names} />
  </div>)
}
