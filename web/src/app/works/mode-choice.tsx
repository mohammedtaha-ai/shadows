// One job: choosing where agents write, for a whole project or for one kind of agent in it.

import { useQueryClient } from '@tanstack/react-query'
import { cn } from 'cn'
import { useId } from 'react'
import { type AgentRole, type AttemptMode, type EffectiveMode, saveModesAnswer, setWorkMode, type WorkMode } from '@/api/work-modes'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { settingsMessages } from './settings-messages'
import { useWorkCommand } from './use-work-command'
import { StricterReason } from './where-line'
import { useWhereWords } from './where-words'

/** Null leaves it to the wider setting. Direct is no choice: Core gives it by a permission only. */
type Choice = WorkMode | null

export function ModeChoice({ projectId, role, title, choices, set, inForce }: {
  projectId: string
  /** Null for the project itself. */
  role: AgentRole | null
  title: string
  choices: readonly { mode: Choice; label: string; about?: string }[]
  set: AttemptMode | null
  inForce: EffectiveMode
}) {
  const t = useMessages(settingsMessages)
  const client = useQueryClient()
  const where = useWhereWords()
  const name = useId()
  const save = useWorkCommand(
    ({ mode }: { mode: Choice }, commandId) => setWorkMode(projectId, commandId, role, mode),
    answer => saveModesAnswer(client, projectId, answer),
  )
  const unreadable = inForce.stricter_because?.kind === 'unreadable_setting'
  // A project with nothing chosen shows what counts for it; a choice nobody can read is shown as none.
  const chosen = save.pending ? save.asked?.mode : unreadable ? undefined : set ?? (role === null ? inForce.mode : null)
  const wide = choices.some(choice => choice.about !== undefined)
  return (
    <fieldset className="space-y-2" aria-busy={save.pending}>
      <legend className={wide ? 'mb-2 text-sm font-semibold' : 'mb-1.5 text-sm'}>{title}</legend>
      <div className={wide ? 'space-y-1.5' : 'flex flex-wrap gap-x-5 gap-y-1.5'}>
        {choices.map(({ mode, label, about }) => (
          <label key={mode ?? 'project'} className={cn('flex items-start gap-2 text-sm', wide && 'rounded-lg border border-border bg-card p-3 has-checked:border-foreground/40')}>
            <input type="radio" name={name} className="mt-1" checked={chosen === mode} onChange={() => save.press({ mode })} />
            <span>{label}{about !== undefined && <span className="mt-0.5 block text-xs text-muted-foreground">{about}</span>}</span>
          </label>
        ))}
      </div>
      <p role="status" className="text-xs text-muted-foreground empty:hidden">{save.pending ? t('saving')
        : unreadable ? <span className="text-warning">{t('unreadableSetting')}</span>
          // A role that follows the project is held by what the project's own line says.
          : inForce.stricter_because !== null && (role === null || set !== null) && <span className="text-warning">{t('counts')} {where({ mode: inForce.mode, from: inForce.from })}{t('countsBecause')}<StricterReason because={inForce.stricter_because} /></span>}</p>
      {save.error !== null && !save.pending && <ErrorLine error={save.error} />}
    </fieldset>
  )
}
