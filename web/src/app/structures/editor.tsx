// One job: change a structure's parts, layers, arrows and rules, then save them as a new version.
// A refused save keeps every edit on the page.
import { cn } from 'cn'
import { Plus, Trash2 } from 'lucide-react'
import { useState } from 'react'
import { saveStructureVersion, structureKeys, type Structure } from '@/api/structures'
import { Button } from '@/components/ui/button'
import { fieldClass } from '@/components/ui/input'
import { ErrorLine } from '../error-line'
import { contentOf, draftOf, newUid, type Draft, type DraftLayer, type DraftPart } from './draft'
import { useCommand } from './use-command'

export function Editor({ structure, latest, draft, onDraft, onSaved, onCancel }: {
  structure: Structure; latest: number; draft: Draft; onDraft: (draft: Draft) => void
  onSaved: (number: number) => void; onCancel: () => void
}) {
  const [note, setNote] = useState('')
  const save = useCommand((command_id, value: { expected_latest: number; note: string; content: ReturnType<typeof contentOf> }) =>
    saveStructureVersion(structure.id, { command_id, ...value }), structureKeys.all, made => onSaved(made.number))
  const content = contentOf(draft)
  const dirty = JSON.stringify(content) !== JSON.stringify(contentOf(draftOf(structure.content)))
  const unnamed = content.parts.some(part => part.name === '' || part.layers.some(layer => layer.id === ''))
  const setPart = (uid: string, change: (part: DraftPart) => DraftPart) =>
    onDraft({ ...draft, parts: draft.parts.map(part => part.uid === uid ? change(part) : part) })
  const removeLayers = (parts: DraftPart[], gone: Set<string>) =>
    parts.map(part => ({ ...part, layers: part.layers.filter(layer => !gone.has(layer.uid))
      .map(layer => ({ ...layer, uses: layer.uses.filter(uid => !gone.has(uid)) })) }))
  const addRule = () => {
    let n = 1
    while (draft.rules.some(rule => rule.id === `P${n}`)) n++
    onDraft({ ...draft, rules: [...draft.rules, { id: `P${n}`, text: '', parts: [] }] })
  }
  return <section aria-label="Edit structure" className="space-y-4">
    {draft.parts.map(part => <div key={part.uid} className="overflow-hidden rounded-2xl border border-border bg-card">
      <div className="grid gap-2 border-b border-border/70 bg-muted/30 p-3 sm:grid-cols-[minmax(0,1fr)_minmax(0,2fr)_auto]">
        <input dir="auto" aria-label="Part name" placeholder="Part name" className={cn(fieldClass, 'font-semibold')} value={part.name}
          onChange={event => setPart(part.uid, p => ({ ...p, name: event.target.value }))} />
        <input dir="auto" aria-label={`What ${part.name} holds`} placeholder="What this part holds" className={fieldClass} value={part.owns}
          onChange={event => setPart(part.uid, p => ({ ...p, owns: event.target.value }))} />
        <Button size="sm" variant="ghost" aria-label={`Remove part ${part.name}`} onClick={() => onDraft({
          rules: draft.rules.map(rule => ({ ...rule, parts: rule.parts.filter(uid => uid !== part.uid) })),
          parts: removeLayers(draft.parts, new Set(part.layers.map(layer => layer.uid))).filter(p => p.uid !== part.uid) })}>
          <Trash2 aria-hidden />Remove</Button>
        <div role="group" aria-label={`What of the design ${part.name} keeps`} className="flex flex-wrap items-center gap-1.5 text-xs sm:col-span-3">
          <span className="text-muted-foreground">Home of the project’s</span>
          <Chip on={part.holds.includes('table')} label="Tables" onClick={() => setPart(part.uid, p => ({ ...p, holds: toggle(p.holds, 'table') }))} />
          <Chip on={part.holds.includes('screen')} label="Screens" onClick={() => setPart(part.uid, p => ({ ...p, holds: toggle(p.holds, 'screen') }))} />
        </div>
      </div>
      <ul className="divide-y divide-border/70">
        {part.layers.map(layer => <LayerRow key={layer.uid} layer={layer} parts={draft.parts} own={part.uid}
          onChange={next => setPart(part.uid, p => ({ ...p, layers: p.layers.map(item => item.uid === next.uid ? next : item) }))}
          onRemove={() => onDraft({ ...draft, parts: removeLayers(draft.parts, new Set([layer.uid])) })} />)}
      </ul>
      <div className="border-t border-border/70 p-2">
        <Button size="sm" variant="ghost" onClick={() => setPart(part.uid, p => ({ ...p,
          layers: [...p.layers, { uid: newUid(), id: '', role: '', required: false, uses: [] }] }))}><Plus aria-hidden />Add layer</Button>
      </div>
    </div>)}
    <Button size="sm" variant="secondary" onClick={() => onDraft({ ...draft, parts: [...draft.parts,
      { uid: newUid(), name: '', owns: '', presence: 'required', holds: [], layerless: false, layers: [] }] })}><Plus aria-hidden />Add part</Button>

    <div className="space-y-2">
      <h3 className="text-sm font-semibold">Rules</h3>
      {draft.rules.map((rule, index) => <div key={rule.id} className="space-y-2 rounded-xl border border-border bg-card p-3">
        <div className="flex gap-2">
          <textarea dir="auto" aria-label={`Rule ${rule.id}`} rows={2} className={fieldClass} value={rule.text}
            onChange={event => onDraft({ ...draft, rules: draft.rules.map((r, i) => i === index ? { ...r, text: event.target.value } : r) })} />
          <Button size="icon-sm" variant="ghost" aria-label={`Remove rule ${rule.id}`} onClick={() => onDraft({ ...draft, rules: draft.rules.filter((_, i) => i !== index) })}><Trash2 aria-hidden /></Button>
        </div>
        <div role="group" aria-label={`Parts rule ${rule.id} is about`} className="flex flex-wrap items-center gap-1.5 text-xs">
          <span className="text-muted-foreground">{rule.parts.length === 0 ? 'All parts, or only:' : 'Only:'}</span>
          {draft.parts.map(part => <Chip key={part.uid} on={rule.parts.includes(part.uid)} label={part.name || 'unnamed'}
            onClick={() => onDraft({ ...draft, rules: draft.rules.map((r, i) => i === index ? { ...r, parts: toggle(r.parts, part.uid) } : r) })} />)}
        </div>
      </div>)}
      <Button size="sm" variant="secondary" onClick={addRule}><Plus aria-hidden />Add rule</Button>
    </div>

    <div className="sticky bottom-0 -mx-1 space-y-2 rounded-xl border border-accent-line/40 bg-popover p-3 shadow-lg">
      {save.error && <ErrorLine error={save.error} />}
      <div className="flex flex-wrap items-center gap-2">
        <input dir="auto" aria-label="What changed" placeholder="What changed, in a few words" className={cn(fieldClass, 'min-w-48 flex-1')}
          value={note} onChange={event => setNote(event.target.value)} />
        <Button onClick={() => save.mutate({ expected_latest: latest, note: note.trim(), content })}
          disabled={save.isPending || !dirty || unnamed}>Save as version {latest + 1}</Button>
        <Button variant="outline" onClick={onCancel}>Discard</Button>
      </div>
      {unnamed && <p className="text-xs text-warning">Give every part and layer a name first.</p>}
      <p className="text-xs text-muted-foreground">Projects keep their version until you move them.</p>
    </div>
  </section>
}

const toggle = <T extends string>(list: T[], item: T): T[] => list.includes(item) ? list.filter(x => x !== item) : [...list, item]

function Chip({ on, label, onClick }: { on: boolean; label: string; onClick: () => void }) {
  return <button type="button" aria-pressed={on} onClick={onClick}
    className={cn('rounded-full border px-2.5 py-1 text-xs transition-colors outline-none focus-visible:ring-3 focus-visible:ring-ring/50',
      on ? 'border-accent-line/60 bg-accent text-accent-foreground' : 'border-border text-muted-foreground hover:text-foreground')}>
    <bdi>{label}</bdi></button>
}

function LayerRow({ layer, parts, own, onChange, onRemove }: {
  layer: DraftLayer; parts: DraftPart[]; own: string; onChange: (layer: DraftLayer) => void; onRemove: () => void
}) {
  const [picking, setPicking] = useState(false)
  const label = (part: DraftPart, item: DraftLayer) => part.uid === own ? item.id || 'unnamed' : `${part.name} · ${item.id || 'unnamed'}`
  const targets = parts.flatMap(part => part.layers.filter(item => item.uid !== layer.uid).map(item => ({ uid: item.uid, label: label(part, item) })))
  const chosen = targets.filter(target => layer.uses.includes(target.uid))
  return <li className="space-y-2 p-3">
    <div className="grid gap-2 grid-cols-[minmax(0,1fr)_auto] sm:grid-cols-[minmax(0,1fr)_minmax(0,2fr)_auto]">
      <input dir="auto" aria-label="Layer name" placeholder="Layer name" className={fieldClass} value={layer.id}
        onChange={event => onChange({ ...layer, id: event.target.value })} />
      <input dir="auto" aria-label={`What ${layer.id} does`} placeholder="What it does" className={cn(fieldClass, 'max-sm:order-1 max-sm:col-span-2')} value={layer.role}
        onChange={event => onChange({ ...layer, role: event.target.value })} />
      <Button size="icon-sm" variant="ghost" aria-label={`Remove layer ${layer.id}`} onClick={onRemove}><Trash2 aria-hidden /></Button>
    </div>
    <div className="flex flex-wrap items-center gap-1.5 text-xs">
      <span className="text-muted-foreground">May use</span>
      {picking ? targets.map(target => <Chip key={target.uid} label={target.label} on={layer.uses.includes(target.uid)}
        onClick={() => onChange({ ...layer, uses: toggle(layer.uses, target.uid) })} />)
        : chosen.length === 0 ? <span className="text-faint-foreground">nothing</span>
          : chosen.map(target => <bdi key={target.uid} className="rounded-full bg-muted px-2 py-0.5">{target.label}</bdi>)}
      <button type="button" aria-expanded={picking} aria-label={`Change what ${layer.id} may use`} className="text-primary underline" onClick={() => setPicking(!picking)}>{picking ? 'Done' : 'Change'}</button>
    </div>
  </li>
}
