import { SkeletonContent } from '@/components/ui/skeleton'
// Only project additions are editable; the base standards remain read-only.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import { type EffectiveStandards, type StandardsAdditions, saveStandardsAdditions } from '@/api/design'
import { type Attempt, attemptFor } from '@/api/command-id'
import { standardsQuery, stageQuery } from '@/api/design'
import { saveStandardsAnswer } from '@/api/design'
import { Button } from '@/components/ui/button'
import { fieldClass as inputClass } from '@/components/ui/input'
import { Nothing, Rows, Section } from '../home/section'
import { ErrorLine } from '../error-line'

const empty: StandardsAdditions = { parts: [], rules: [] }

function draftOf(content: StandardsAdditions) {
  return { parts: content.parts.map(part => ({ name: part.name, owns: part.owns })),
    rules: content.rules.map(rule => ({ id: rule.id, text: rule.text, partsText: rule.parts.join(', ') })) }
}
type Draft = ReturnType<typeof draftOf>
function contentOf(draft: Draft): StandardsAdditions {
  return { parts: draft.parts, rules: draft.rules.map(rule => ({ id: rule.id, text: rule.text,
    parts: rule.partsText.split(',').map(part => part.trim()).filter(Boolean) })) }
}
function same(a: Draft, b: Draft) { return JSON.stringify(a) === JSON.stringify(b) }

export function StandardsView({ projectId }: { projectId: string }) {
  const saved = useQuery(standardsQuery(projectId))
  return <section className="space-y-8">
    {saved.isPending && <SkeletonContent label="Loading standards…" layout="form" />}
    {saved.error !== null && <ErrorLine error={saved.error} />}
    {saved.data !== undefined && <>
      <Section title={`Part kinds · base v${saved.data.base.version}`}>
        <div className="grid gap-3">{saved.data.base.parts.map(part => <div key={part.name} className="overflow-hidden rounded-xl border border-border bg-card">
          <div className="px-4 py-3">
            <p className="flex flex-wrap items-center gap-2 text-sm font-semibold"><bdi>{part.name}</bdi>
              <span className="rounded-full bg-muted px-2 py-0.5 text-2xs font-medium text-muted-foreground">{part.presence === 'waivable' ? 'waivable with a reason' : part.presence}</span></p>
            <p dir="auto" className="mt-1 text-sm text-muted-foreground">{part.owns}</p>
          </div>
          {part.layers.length === 0 ? <p className="border-t border-border/70 px-4 py-2.5 text-xs text-muted-foreground">No layers in the catalog.</p>
            : <details className="border-t border-border/70"><summary className="cursor-pointer px-4 py-2.5 text-xs text-muted-foreground hover:text-foreground">
              {part.layers.length === 1 ? '1 layer' : `${part.layers.length} layers`}: {part.layers.map(layer => layer.id).join(', ')}</summary>
              <div className="overflow-x-auto"><table className="w-full text-start text-xs" aria-label={`${part.name} layers`}>
            <thead className="text-muted-foreground"><tr>{['Layer','Role','Required','May use'].map(label => <th key={label} className="px-4 py-2 text-start font-medium">{label}</th>)}</tr></thead>
            <tbody>{part.layers.map(layer => <tr key={layer.id} className="border-t border-border/70 align-top">
              <th scope="row" className="px-4 py-2 text-start font-medium">{layer.id}</th><td className="px-4 py-2" dir="auto">{layer.role}</td>
              <td className="px-4 py-2">{layer.required ? 'Yes' : 'No'}</td>
              <td className="px-4 py-2 text-muted-foreground">{layer.may_use.map(ref => ref.part_kind ? `${ref.part_kind}.${ref.layer}` : ref.layer).join(', ') || 'Nothing'}</td>
            </tr>)}</tbody>
          </table></div></details>}
        </div>)}</div>
      </Section>
      <Section title="Rules" count={saved.data.base.rules.length}>
        <Rows>{saved.data.base.rules.map(rule => <li key={rule.id} className="flex gap-3 px-4 py-3 text-sm">
          <span className="w-8 shrink-0 pt-0.5 font-mono text-2xs text-faint-foreground"><bdi>{rule.id}</bdi></span>
          <span dir="auto" className="min-w-0 flex-1">{rule.text}</span>
          <span className="shrink-0 text-xs text-muted-foreground max-sm:hidden"><bdi>{rule.parts.length > 0 ? rule.parts.join(', ') : 'all parts'}</bdi></span>
        </li>)}</Rows>
      </Section>
      <Editor key={projectId} projectId={projectId} saved={saved.data} />
    </>}
  </section>
}

function Editor({ projectId, saved }: { projectId: string; saved: EffectiveStandards }) {
  const client = useQueryClient()
  const [base, setBase] = useState(saved.additions)
  const [draft, setDraft] = useState(() => draftOf(saved.additions?.content ?? empty))
  const pending = useRef<Attempt | null>(null)
  if ((base?.number ?? 0) !== (saved.additions?.number ?? 0)) {
    setBase(saved.additions)
    if (same(draft, draftOf(base?.content ?? empty))) setDraft(draftOf(saved.additions?.content ?? empty))
  }
  const save = useMutation({
    mutationFn: ({ commandId, content }: { commandId: string; content: StandardsAdditions }) => saveStandardsAdditions(projectId, commandId, content),
    onSuccess: async version => {
      pending.current = null
      await saveStandardsAnswer(client, projectId, saved, version)
      void client.invalidateQueries({ queryKey: stageQuery(projectId).queryKey })
    },
  })
  const submit = () => {
    const content = contentOf(draft)
    pending.current = attemptFor(pending.current, { content })
    save.mutate({ commandId: pending.current.commandId, content })
  }
  const addRule = () => {
    let number = 1
    while (draft.rules.some(rule => rule.id === `P${number}`)) number++
    setDraft({ ...draft, rules: [...draft.rules, { id: `P${number}`, text: '', partsText: '' }] })
  }
  const dirty = JSON.stringify(contentOf(draft)) !== JSON.stringify(contentOf(draftOf(saved.additions?.content ?? empty)))
  return <Section title="Project additions">
    {draft.parts.length === 0 && draft.rules.length === 0 && <Nothing>Nothing added yet. Add a rule this project must keep, or a part kind of its own.</Nothing>}
    {draft.parts.map((part, index) => <div key={index} className="space-y-2 rounded-xl border border-border bg-card p-4">
      <label className="block space-y-1 text-sm"><span>Part name</span>
        <input dir="auto" aria-label={`Part ${index + 1} name`} value={part.name} className={inputClass}
          onChange={event => setDraft({ ...draft, parts: draft.parts.map((p, i) => i === index ? { ...p, name: event.target.value } : p) })} />
      </label>
      <label className="block space-y-1 text-sm"><span>Owns</span>
        <textarea dir="auto" aria-label={`Part ${index + 1} owns`} value={part.owns} className={inputClass}
          onChange={event => setDraft({ ...draft, parts: draft.parts.map((p, i) => i === index ? { ...p, owns: event.target.value } : p) })} />
      </label>
      <Button size="sm" variant="secondary" aria-label={`Remove part ${index + 1}`} onClick={() => setDraft({ ...draft, parts: draft.parts.filter((_, i) => i !== index) })}>Remove</Button>
    </div>)}
    {draft.rules.map((rule, index) => <div key={rule.id} className="space-y-2 rounded-xl border border-border bg-card p-4">
      <p className="text-sm"><bdi dir="auto">{rule.id}</bdi></p>
      <label className="block space-y-1 text-sm"><span>Rule text</span>
        <textarea dir="auto" aria-label={`Rule ${rule.id} text`} value={rule.text} className={inputClass}
          onChange={event => setDraft({ ...draft, rules: draft.rules.map((r, i) => i === index ? { ...r, text: event.target.value } : r) })} />
      </label>
      <label className="block space-y-1 text-sm"><span>Parts (comma-separated; empty means all)</span>
        <input dir="auto" aria-label={`Rule ${rule.id} parts`} value={rule.partsText} className={inputClass}
          onChange={event => setDraft({ ...draft, rules: draft.rules.map((r, i) => i === index ? { ...r, partsText: event.target.value } : r) })} />
      </label>
      <Button size="sm" variant="secondary" aria-label={`Remove rule ${rule.id}`} onClick={() => setDraft({ ...draft, rules: draft.rules.filter((_, i) => i !== index) })}>Remove</Button>
    </div>)}
    <div className="flex gap-2">
      <Button size="sm" variant="secondary" onClick={() => setDraft({ ...draft, parts: [...draft.parts, { name: '', owns: '' }] })}>Add part</Button>
      <Button size="sm" variant="secondary" onClick={addRule}>Add rule</Button>
    </div>
    <div className="flex items-center gap-3">
      <Button size="lg" onClick={submit} disabled={save.isPending || !dirty}>Save</Button>
      <span className="text-xs text-muted-foreground">{saved.additions == null ? 'Not saved yet' : `version ${saved.additions.number}`}</span>
    </div>
    {save.error !== null && <ErrorLine error={save.error} />}
  </Section>
}
