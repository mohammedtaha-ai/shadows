// One job: a work's command that did not go through: Core's no as a sentence with its files and the next
// step, any other failure as every page tells it.

import { CircleAlert } from 'lucide-react'
import { workRefusal } from '@/api/works'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { SystemWords } from '../system-words'
import { heldMessages } from './held-messages'
import { NameList, PathList } from './name-list'
import { refusalMessages } from './refusal-messages'
import { NamedWork } from './work-name'

type Code = Exclude<keyof typeof refusalMessages.en, `${string}Next`>
const isCode = (code: string): code is Code => code in refusalMessages.en && `${code}Next` in refusalMessages.en

export function Refusal({ projectId, prefix, error }: { projectId: string; prefix?: string; error: Error | null }) {
  const t = useMessages(refusalMessages)
  const words = useMessages(heldMessages)
  if (error === null) return null
  const refusal = workRefusal(error)
  if (refusal === null) return <ErrorLine error={error} />
  const known = isCode(refusal.code)
  const code = known ? refusal.code as Code : 'other'
  return (
    <div role="alert" data-refusal={refusal.code} className="flex items-start gap-2 rounded-lg border border-destructive/50 bg-destructive/10 p-3 text-sm">
      <CircleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-destructive-foreground" />
      <div className="min-w-0 space-y-1.5">
        <p>{t(code)}</p>
        <NameList label={words('worksLabel')} names={refusal.works.map(id => ({ key: id, name: <NamedWork projectId={projectId} id={id} /> }))} />
        <PathList label={words('filesLabel')} prefix={prefix} paths={refusal.files} />
        <p className="text-muted-foreground">{t(`${code}Next`)}</p>
        {(!known || code === 'cannot_open') && <SystemWords message={refusal.reason} />}
      </div>
    </div>
  )
}
