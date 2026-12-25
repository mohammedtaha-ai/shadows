// One job: the names a sentence points at, the first few in view and the rest one press away.

import { type ReactNode, useState } from 'react'
import { useMessages } from '@/i18n'
import { heldMessages } from './held-messages'
import { projectPath } from './project-path'

const SHOWN = 6

/** `label` names the list for a screen reader. Paths read left to right whatever the page does. */
export function NameList({ label, names, shown = SHOWN }: { label: string; names: readonly { key: string; name: ReactNode }[]; shown?: number }) {
  const t = useMessages(heldMessages)
  const [all, setAll] = useState(false)
  if (names.length === 0) return null
  const rows = all ? names : names.slice(0, shown)
  return (
    <div className="space-y-1">
      <ul aria-label={label} className="max-h-56 space-y-0.5 overflow-y-auto text-xs">
        {rows.map(({ key, name }) => <li key={key} className="break-words">{name}</li>)}
      </ul>
      {rows.length < names.length && <button type="button" onClick={() => setAll(true)}
        className="rounded-sm text-xs underline underline-offset-2 outline-none hover:no-underline focus-visible:ring-2 focus-visible:ring-ring">
        {t('more', { n: names.length - rows.length })}</button>}
    </div>
  )
}

/** `prefix` is where the project's folder lies in the repository, for paths that Git named. */
export function PathList({ label, paths, prefix = '', shown }: { label: string; paths: readonly string[]; prefix?: string; shown?: number }) {
  return <NameList label={label} shown={shown}
    names={paths.map(path => ({ key: path, name: <bdi dir="ltr" className="font-mono break-all">{projectPath(prefix, path)}</bdi> }))} />
}
