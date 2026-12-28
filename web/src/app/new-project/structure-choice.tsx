// One job: which structure a new project starts on.
import { structureAbout, structureName } from '@/app/structures/named'
import { tr } from '@/i18n'
import type { StructureSummary } from '@/api/structures'
import { fieldClass } from '@/components/ui/input'

export function StructureChoice({ structures, value, onChange }: {
  structures: StructureSummary[]; value: string | undefined; onChange: (id: string) => void
}) {
  const chosen = structures.find(item => item.id === value)
  return <label className="grid gap-1.5">
    <span className="text-xs font-medium text-muted-foreground">{tr('newProject.structure')}</span>
    <select className={fieldClass} value={value ?? ''} onChange={event => onChange(event.target.value)}>
      {structures.filter(item => !item.archived).map(item => <option key={item.id} value={item.id}>{structureName(item)}</option>)}
    </select>
    <span className="text-[11px] text-faint-foreground">
      {chosen && <span dir="auto">{structureAbout(chosen)} </span>}
      {chosen?.name !== 'Small' && structures.some(item => item.shipped && item.name === 'Small') && tr('newProject.smallFitsAnAppOfOnlyA')}
    </span>
  </label>
}
