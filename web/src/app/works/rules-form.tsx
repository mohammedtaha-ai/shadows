// One job: the person's rules for a result that comes in without them, and what still keeps it waiting.

import { useQueryClient } from '@tanstack/react-query'
import { useId, useState } from 'react'
import { type SavedPolicy, saveModesAnswer, setWorkPolicy, type WorkPolicy } from '@/api/work-modes'
import { fieldClass, Input } from '@/components/ui/input'
import { useMessages } from '@/i18n'
import { settingPlace } from '../kept-words'
import { SettingSave } from './setting-save'
import { settingsMessages } from './settings-messages'
import { linesOf } from './typed-lines'
import { useSettingDraft } from './use-setting-draft'
import { useWorkCommand } from './use-work-command'

/** Null for an empty field, undefined for what is no whole number. A person may type Arabic digits. */
function wholeNumber(text: string): number | null | undefined {
  const digits = text.trim().replace(/[٠-٩]/g, digit => String(digit.charCodeAt(0) - 0x0660)).replace(/[۰-۹]/g, digit => String(digit.charCodeAt(0) - 0x06F0))
  if (digits === '') return null
  return /^\d{1,9}$/.test(digits) ? Number(digits) : undefined
}

export function RulesForm({ projectId, saved, used }: {
  projectId: string
  saved: SavedPolicy
  /** Whether any setting of the project leads to these rules. */
  used: boolean
}) {
  const t = useMessages(settingsMessages)
  const client = useQueryClient()
  const ids = { files: useId(), lines: useId(), sensitive: useId(), hint: useId(), packages: useId() }
  const policy = saved.kind === 'set' ? saved.policy : null
  const files = useSettingDraft(settingPlace(projectId, 'max_files'), String(policy?.max_files ?? ''))
  const lines = useSettingDraft(settingPlace(projectId, 'max_lines'), String(policy?.max_lines ?? ''))
  const sensitive = useSettingDraft(settingPlace(projectId, 'sensitive'), (policy?.sensitive ?? []).join('\n'))
  const [packages, setPackages] = useState<boolean | null>(null)
  const allowed = packages ?? policy?.allow_new_dependencies ?? false
  const settle = () => { files.settle(); lines.settle(); sensitive.settle(); setPackages(null) }
  const save = useWorkCommand(
    (next: WorkPolicy, commandId) => setWorkPolicy(projectId, commandId, next),
    async answer => {
      await saveModesAnswer(client, projectId, answer)
      settle()
    },
  )
  const [maxFiles, maxLines] = [wholeNumber(files.text), wholeNumber(lines.text)]
  const valid = maxFiles !== undefined && maxLines !== undefined
  const changed = files.changed || lines.changed || sensitive.changed || (packages !== null && packages !== (policy?.allow_new_dependencies ?? false))
  const missing = policy === null ? [] : [policy.max_files === null && t('missingFiles'), policy.max_lines === null && t('missingLines')].filter(part => part !== false)
  const number = (id: string, label: 'maxFiles' | 'maxLines', field: typeof files, value: number | null | undefined) => (
    <div className="space-y-1">
      <label htmlFor={id} className="block text-sm">{t(label)}</label>
      <Input id={id} dir="ltr" inputMode="numeric" value={field.text} readOnly={save.pending} onChange={event => field.write(event.target.value)}
        aria-invalid={value === undefined || undefined} aria-describedby={value === undefined ? `${id}-wrong` : undefined} className="max-w-32 text-start" />
      {value === undefined && <p id={`${id}-wrong`} role="alert" className="text-xs text-destructive-foreground">{t('wholeNumber')}</p>}
    </div>
  )
  return (
    <form className="space-y-4" onSubmit={event => {
      event.preventDefault()
      if (valid && changed) save.press({ max_files: maxFiles, max_lines: maxLines, sensitive: linesOf(sensitive.text), allow_new_dependencies: allowed })
    }}>
      <div className="space-y-1">
        <h2 className="text-sm font-semibold">{t('rulesTitle')}</h2>
        <p className={saved.kind === 'set' && missing.length === 0 ? 'text-xs text-muted-foreground' : 'text-xs text-warning'}>
          {saved.kind === 'none' ? t('rulesNone') : saved.kind === 'unreadable' ? t('rulesUnreadable')
            : missing.length > 0 ? t('rulesMissing', { missing: missing.join(' · ') }) : t('rulesSet')}</p>
        {!used && <p className="text-xs text-muted-foreground">{t('rulesUnused')}</p>}
      </div>
      <div className="flex flex-wrap gap-x-8 gap-y-3">
        {number(ids.files, 'maxFiles', files, maxFiles)}
        {number(ids.lines, 'maxLines', lines, maxLines)}
      </div>
      <div className="space-y-1">
        <label htmlFor={ids.sensitive} className="block text-sm">{t('sensitive')}</label>
        <textarea id={ids.sensitive} dir="ltr" rows={3} spellCheck={false} value={sensitive.text} readOnly={save.pending} placeholder={t('sensitiveExample')}
          aria-describedby={ids.hint} onChange={event => sensitive.write(event.target.value)} className={`${fieldClass} block resize-y font-mono text-xs`} />
        <p id={ids.hint} className="text-xs text-muted-foreground">{t('sensitiveHint')}</p>
      </div>
      <div>
        <label className="flex items-center gap-2 text-sm">
          <input type="checkbox" checked={allowed} aria-describedby={ids.packages} onChange={event => { if (!save.pending) setPackages(event.target.checked) }} />{t('dependencies')}
        </label>
        <p id={ids.packages} className="mt-0.5 text-xs text-muted-foreground">{t('dependenciesAbout')}</p>
      </div>
      <p className="text-xs text-muted-foreground">{t('always')}</p>
      <SettingSave label="saveRules" changed={changed} valid={valid} command={save} onDrop={settle} />
    </form>
  )
}
