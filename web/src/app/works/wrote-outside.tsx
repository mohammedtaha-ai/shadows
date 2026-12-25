// One job: the files an agent changed outside the folder it worked in: the first ones, and the rest one press away.

import { useMessages } from '@/i18n'
import { PathList } from './name-list'
import { whereMessages } from './where-messages'

export function WroteOutside({ paths }: { paths: readonly string[] }) {
  const t = useMessages(whereMessages)
  if (paths.length === 0) return null
  return <div className="space-y-0.5 text-xs">
    <p className="text-warning">{t('wroteOutside')}</p>
    <PathList label={t('wroteOutside')} paths={paths} shown={3} />
  </div>
}
