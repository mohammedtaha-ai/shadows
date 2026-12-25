// One job: the files git does not keep that every new work gets its own copy of.

import { useQueryClient } from '@tanstack/react-query'
import { useId } from 'react'
import { saveModesAnswer, setWorkCopies } from '@/api/work-modes'
import { fieldClass } from '@/components/ui/input'
import { useMessages } from '@/i18n'
import { settingPlace } from '../kept-words'
import { SettingSave } from './setting-save'
import { settingsMessages } from './settings-messages'
import { linesOf } from './typed-lines'
import { useSettingDraft } from './use-setting-draft'
import { useWorkCommand } from './use-work-command'

export function CopiesForm({ projectId, copies }: { projectId: string; copies: readonly string[] }) {
  const t = useMessages(settingsMessages)
  const client = useQueryClient()
  const id = useId()
  const list = useSettingDraft(settingPlace(projectId, 'copies'), copies.join('\n'))
  const save = useWorkCommand(
    ({ paths }: { paths: string[] }, commandId) => setWorkCopies(projectId, commandId, paths),
    async answer => {
      await saveModesAnswer(client, projectId, answer)
      list.settle()
    },
  )
  return (
    <form className="space-y-3" onSubmit={event => { event.preventDefault(); if (list.changed) save.press({ paths: linesOf(list.text) }) }}>
      <div className="space-y-1">
        <h2 className="text-sm font-semibold">{t('copiesTitle')}</h2>
        <p className="text-xs text-muted-foreground">{t('copiesAbout')}</p>
        {copies.length === 0 && <p className="text-xs text-muted-foreground">{t('copiesNone')}</p>}
      </div>
      <div className="space-y-1">
        <label htmlFor={id} className="block text-sm">{t('copiesLabel')}</label>
        <textarea id={id} dir="ltr" rows={3} spellCheck={false} value={list.text} readOnly={save.pending} placeholder={t('copiesExample')}
          onChange={event => list.write(event.target.value)} className={`${fieldClass} block resize-y font-mono text-xs`} />
      </div>
      <SettingSave label="saveCopies" changed={list.changed} command={save} onDrop={list.settle} />
    </form>
  )
}
