// One job: the first files an agent changed outside its folder and how many more, inside a row that leads to them all.
// The home pages draw it, so it brings no list and no notice with it.

import { useMessages } from '@/i18n'
import { whereMessages } from './where-messages'

const SHOWN = 3

export function WroteOutsideBrief({ paths }: { paths: readonly string[] }) {
  const t = useMessages(whereMessages)
  if (paths.length === 0) return null
  return <span className="block space-y-0.5 text-xs">
    <span className="block text-warning">{t('wroteOutside')}</span>
    {paths.slice(0, SHOWN).map(path => <bdi key={path} dir="ltr" className="block w-fit max-w-full break-all font-mono text-muted-foreground">{path}</bdi>)}
    {paths.length > SHOWN && <span className="block text-muted-foreground">{t('andMore', { n: paths.length - SHOWN })}</span>}
  </span>
}
