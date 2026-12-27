import { tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { providerPresetsQuery } from '@/api/aylul-profiles'
import { ErrorLine } from '../error-line'
import { useState } from 'react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { presetGroups, type PresetGroup } from './provider-presets'

export function ProviderPicker({ onChoose }: { onChoose: (group: PresetGroup | null) => void }) {
  const presets = useQuery(providerPresetsQuery)
  const [search, setSearch] = useState('')
  const [picked, setPicked] = useState<PresetGroup | null | undefined>()
  const groups = presetGroups(presets.data ?? []).filter(group => group.name.toLowerCase().includes(search.trim().toLowerCase()))
  return <div className="space-y-4">
    {presets.error && <ErrorLine error={presets.error} />}
    <Input aria-label={tr('agents.searchProviders')} placeholder={tr('agents.searchProviders')} value={search} onChange={event => setSearch(event.target.value)} />
    <div className="grid grid-cols-2 gap-3">
      {groups.map(group => <button type="button" key={group.name} aria-pressed={picked?.name === group.name}
        className="rounded-lg border border-border p-4 text-left aria-pressed:border-accent-line aria-pressed:bg-secondary"
        onClick={() => setPicked(group)}>{group.name}</button>)}
      <button type="button" aria-pressed={picked === null} className="rounded-lg border border-border p-4 text-left aria-pressed:border-accent-line aria-pressed:bg-secondary"
        onClick={() => setPicked(null)}>{tr('agents.custom')}</button>
    </div>
    {groups.length === 0 && <p className="text-sm text-muted-foreground">{tr('agents.noProviderMatches')}</p>}
    <Button type="button" disabled={picked === undefined} onClick={() => { if (picked !== undefined) onChoose(picked) }}>{tr('agents.next')}</Button>
  </div>
}
