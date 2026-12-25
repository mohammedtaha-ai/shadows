// One job: what happened to one file: new, changed or gone, by how many lines, and by whom.

import type { WorkFile, Writer } from '@/api/works'
import { Ltr, useMessages } from '@/i18n'
import { filesMessages } from './files-messages'

export function FileKind({ change }: { change: WorkFile['change'] }) {
  const t = useMessages(filesMessages)
  return <span className="w-14 shrink-0 text-xs text-muted-foreground">{t(change)}</span>
}

/** Nothing for a file that is not text: it has no lines to count. */
export function FileCount({ file: { added, removed } }: { file: WorkFile }) {
  if (!added && !removed) return null
  return (
    <Ltr><span className="shrink-0 font-mono text-xs tabular-nums">
      {!!added && <span className="text-success">+{added}</span>}{!!added && !!removed && ' '}
      {!!removed && <span className="text-destructive-foreground">−{removed}</span>}
    </span></Ltr>
  )
}

export function Writers({ writers }: { writers: readonly Writer[] }) {
  const t = useMessages(filesMessages)
  const names = [...new Set(writers.map(writer => writer.kind === 'agent' ? writer.name : t(writer.kind === 'person' ? 'you' : 'unknownWriter')))]
  return <span className="text-xs text-muted-foreground">
    {(names.length === 0 ? [t('unknownWriter')] : names).map((name, index) => <span key={name}>{index > 0 && t('and')}<bdi>{name}</bdi></span>)}
  </span>
}
