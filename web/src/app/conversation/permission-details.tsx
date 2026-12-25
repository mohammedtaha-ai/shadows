// One job: what an agent told of the action it asks to be allowed, beside its title.
import type { PermissionDetails as Details } from '@/api/permissions'
import { Ltr, useMessages } from '@/i18n'
import { permissionMessages } from './permission-messages'
import { useReasonWords } from './permission-words'

const KINDS = {
  read: 'kindRead', edit: 'kindEdit', delete: 'kindDelete', move: 'kindMove', search: 'kindSearch', execute: 'kindExecute', fetch: 'kindFetch',
} as const

/** Only what its program sent: a thing it left out is not shown, and nothing here is Shadows' own judgement. */
export function PermissionDetails({ details }: { details: Details }) {
  const t = useMessages(permissionMessages)
  const known = useReasonWords()
  const { kind, tool, description, reason, server, targets = [] } = details
  const what = kind && Object.hasOwn(KINDS, kind) ? t(KINDS[kind as keyof typeof KINDS]) : null
  if (what === null && !tool && !description && !reason && !server && targets.length === 0) return null
  return (
    <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 gap-y-1 text-xs [&_dd]:[overflow-wrap:anywhere] [&_dt]:text-muted-foreground">
      {description && <><dt>{t('detailSays')}</dt><dd><bdi>{description}</bdi></dd></>}
      {reason && <><dt>{t('detailWhy')}</dt><dd>{known(reason) ?? <><bdi>{reason}</bdi> <span className="text-muted-foreground">({t('ownReason')})</span></>}</dd></>}
      {(what !== null || tool) && <><dt>{t('detailKind')}</dt><dd>{what}{what !== null && tool && ' · '}{tool && <Ltr><code>{tool}</code></Ltr>}</dd></>}
      {server && <><dt>{t('detailServer')}</dt><dd><Ltr><code>{server.name}</code></Ltr>{server.source && <> (<Ltr>{server.source}</Ltr>)</>}</dd></>}
      {targets.length > 0 && <><dt>{t('detailTargets')}</dt><dd><ul className="space-y-0.5">{targets.map(target => <li key={target}><Ltr><code>{target}</code></Ltr></li>)}</ul></dd></>}
    </dl>
  )
}
