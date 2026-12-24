import { useState } from 'react'
import { Input } from '@/components/ui/input'
import { Button } from '@/components/ui/button'
import { Ltr, useMessages } from '@/i18n'
import { agentsMessages } from './messages'

export type ModelPick = { id: string; contextWindow?: number | null }
type ListedModel = { id: string; context_window?: number | null }

export function ProviderModels({ listed, picked, onChange, manual, onManualChange, refusal }: {
  listed: ListedModel[]
  picked: ModelPick[]
  onChange: (picked: ModelPick[]) => void
  manual: string
  onManualChange: (value: string) => void
  refusal: { field: string; message: string } | null
}) {
  const t = useMessages(agentsMessages)
  const [search, setSearch] = useState('')
  const add = () => {
    onChange([...picked, { id: manual, contextWindow: listed.find(item => item.id === manual)?.context_window }]); onManualChange('')
  }
  const rows = [...picked.map((pick, index) => ({ id: pick.id, context_window: pick.contextWindow, index })), ...listed.filter(item => !picked.some(pick => pick.id === item.id)).map(item => ({ ...item, index: -1 }))]
  return <section className="grid gap-3" aria-label={t('providerModels')}>
    {rows.length > 0 && <Input aria-label={t('searchModels')} placeholder={t('searchModels')} value={search} onChange={event => setSearch(event.target.value)} />}
    <div className="max-h-64 space-y-3 overflow-y-auto">
      {rows.filter(row => row.id.toLowerCase().includes(search.toLowerCase()) || (refusal?.field.startsWith(`models[${row.index}].`) ?? false)).map(row => {
        const index = row.index
        const chosen = picked[index]
        return <div key={`${index}:${row.id}`} className="grid gap-2 rounded border border-border p-3">
          <label className="flex gap-2 text-sm"><input type="checkbox" aria-label={row.id} checked={!!chosen} onChange={event => {
            onChange(event.target.checked ? [...picked, { id: row.id, contextWindow: row.context_window }] : picked.filter((_, position) => position !== index))
          }} /><Ltr>{row.id}</Ltr></label>
          {chosen && refusal?.field === `models[${index}].id` && <p role="alert" className="text-xs text-destructive-foreground">{refusal.message}</p>}
          {chosen && <div className="flex flex-wrap items-center gap-3">
            <label className="flex gap-2 text-xs"><input type="radio" name="provider-default-model" aria-label={t('modelDefaultFor', { id: row.id })} checked={index === 0} onChange={() => onChange([chosen, ...picked.filter((_, position) => position !== index)])} />{t('modelDefault')}</label>
            <label className="text-xs">{t('contextWindow')}<Input type="number" dir="ltr" aria-label={t('contextWindowFor', { id: row.id })} value={chosen.contextWindow ?? ''} onChange={event => onChange(picked.map((pick, position) => position === index ? { ...pick, contextWindow: event.target.value === '' ? undefined : Number(event.target.value) } : pick))} /><span>{t('contextBlank')}</span></label>
            {refusal?.field === `models[${index}].context_window` && <p role="alert" className="text-xs text-destructive-foreground">{refusal.message}</p>}
          </div>}
        </div>
      })}
    </div>
    <div className="flex gap-2"><Input aria-label={t('addModelById')} placeholder={t('addModelById')} dir="ltr" value={manual} onChange={event => onManualChange(event.target.value)}
      onKeyDown={event => {
        // An Enter that confirms an IME composition is not an Add; Safari reports it
        // after compositionend, with only keyCode 229 to tell it apart.
        if (event.key !== 'Enter' || event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229) return
        // Enter here would otherwise submit the provider form with the id still unadded.
        event.preventDefault(); add()
      }} />
      <Button type="button" variant="outline" onClick={add}>{t('add')}</Button>
    </div>
    {refusal?.field === 'models' && <p role="alert" className="text-xs text-destructive-foreground">{refusal.message}</p>}
  </section>
}
