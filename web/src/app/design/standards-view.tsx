import { SkeletonContent } from '@/components/ui/skeleton'
// Only project additions are editable; the base standards remain read-only.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import { type EffectiveStandards, type StandardsAdditions, saveStandardsAdditions } from '@/api/design'
import { type Attempt, attemptFor } from '@/api/command-id'
import { standardsQuery, stageQuery } from '@/api/design'
import { saveStandardsAnswer } from '@/api/design'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'
import { Ltr, useMessages } from '@/i18n'
import { designMessages } from '../design-messages'

const inputClass = 'w-full rounded-md border border-input bg-input-background px-3 py-2 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring'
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
  const t = useMessages(designMessages)
  const saved = useQuery(standardsQuery(projectId))
  const presence = (value: string) =>
    value === 'waivable' ? t('presenceWaivable') : value === 'required' ? t('presenceRequired')
      : value === 'optional' ? t('presenceOptional') : value
  return <section className="space-y-5">
    <h2 className="text-lg font-medium">{t('standards')}</h2>
    {saved.isPending && <SkeletonContent label={t('loadingStandards')} layout="form" />}
    {saved.error !== null && <ErrorLine error={saved.error} />}
    {saved.data !== undefined && <>
      <section className="space-y-2">
        <h3 className="text-sm font-medium">{t('partKinds', { version: saved.data.base.version })}</h3>
        {saved.data.base.parts.map(part => <div key={part.name} className="rounded-md border p-3 text-sm">
          <p><bdi>{part.name}</bdi> · {presence(part.presence)}</p>
          <p dir="auto">{part.owns}</p>
          {part.layers.length === 0 ? <p className="mt-3 text-xs text-muted-foreground">{t('noLayersInCatalog')}</p>
            : <div className="mt-3 overflow-x-auto"><table className="w-full text-start text-xs" aria-label={t('layersOf', { title: part.name })}>
            <thead><tr>{(['columnLayer','columnRole','columnRequired','columnMayUse'] as const).map(label => <th key={label} className="p-2">{t(label)}</th>)}</tr></thead>
            <tbody>{part.layers.map(layer => <tr key={layer.id} className="border-t border-border">
              <th scope="row" className="p-2">{layer.id}</th><td className="p-2" dir="auto">{layer.role}</td>
              <td className="p-2">{layer.required ? t('yes') : t('no')}</td>
              <td className="p-2">{layer.may_use.length === 0 ? t('nothing') : <Ltr>{layer.may_use.map(ref => ref.part_kind ? `${ref.part_kind}.${ref.layer}` : ref.layer).join(', ')}</Ltr>}</td>
            </tr>)}</tbody>
          </table></div>}
        </div>)}
      </section>
      <section className="space-y-2">
        <h3 className="text-sm font-medium">{t('rules')}</h3>
        {saved.data.base.rules.map(rule => <div key={rule.id} className="rounded-md border p-3 text-sm">
          <p><bdi>{rule.id}</bdi> · <bdi>{rule.parts.length > 0 ? rule.parts.join(', ') : t('allParts')}</bdi></p>
          <p dir="auto">{rule.text}</p>
        </div>)}
      </section>
      <Editor key={projectId} projectId={projectId} saved={saved.data} />
    </>}
  </section>
}

function Editor({ projectId, saved }: { projectId: string; saved: EffectiveStandards }) {
  const t = useMessages(designMessages)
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
  return <section className="space-y-3">
    <h3 className="text-sm font-medium">{t('projectAdditions')}</h3>
    {draft.parts.map((part, index) => <div key={index} className="space-y-2 rounded-md border p-3">
      <label className="block space-y-1 text-sm"><span>{t('partName')}</span>
        <input dir="auto" aria-label={t('partNameN', { n: index + 1 })} value={part.name} className={inputClass}
          onChange={event => setDraft({ ...draft, parts: draft.parts.map((p, i) => i === index ? { ...p, name: event.target.value } : p) })} />
      </label>
      <label className="block space-y-1 text-sm"><span>{t('owns')}</span>
        <textarea dir="auto" aria-label={t('partOwnsN', { n: index + 1 })} value={part.owns} className={inputClass}
          onChange={event => setDraft({ ...draft, parts: draft.parts.map((p, i) => i === index ? { ...p, owns: event.target.value } : p) })} />
      </label>
      <Button size="sm" variant="secondary" aria-label={t('removePartN', { n: index + 1 })} onClick={() => setDraft({ ...draft, parts: draft.parts.filter((_, i) => i !== index) })}>{t('remove')}</Button>
    </div>)}
    {draft.rules.map((rule, index) => <div key={rule.id} className="space-y-2 rounded-md border p-3">
      <p className="text-sm"><bdi dir="auto">{rule.id}</bdi></p>
      <label className="block space-y-1 text-sm"><span>{t('ruleText')}</span>
        <textarea dir="auto" aria-label={t('ruleTextOf', { id: rule.id })} value={rule.text} className={inputClass}
          onChange={event => setDraft({ ...draft, rules: draft.rules.map((r, i) => i === index ? { ...r, text: event.target.value } : r) })} />
      </label>
      <label className="block space-y-1 text-sm"><span>{t('ruleParts')}</span>
        <input dir="auto" aria-label={t('rulePartsOf', { id: rule.id })} value={rule.partsText} className={inputClass}
          onChange={event => setDraft({ ...draft, rules: draft.rules.map((r, i) => i === index ? { ...r, partsText: event.target.value } : r) })} />
      </label>
      <Button size="sm" variant="secondary" aria-label={t('removeRuleOf', { id: rule.id })} onClick={() => setDraft({ ...draft, rules: draft.rules.filter((_, i) => i !== index) })}>{t('remove')}</Button>
    </div>)}
    <div className="flex gap-2">
      <Button size="sm" variant="secondary" onClick={() => setDraft({ ...draft, parts: [...draft.parts, { name: '', owns: '' }] })}>{t('addPart')}</Button>
      <Button size="sm" variant="secondary" onClick={addRule}>{t('addRule')}</Button>
    </div>
    <div className="flex items-center gap-3">
      <Button size="sm" onClick={submit} disabled={save.isPending || !dirty}>{t('save')}</Button>
      <span className="text-xs text-muted-foreground">{saved.additions == null ? t('notSavedYet') : t('versionN', { n: saved.additions.number })}</span>
    </div>
    {save.error !== null && <ErrorLine error={save.error} />}
  </section>
}
