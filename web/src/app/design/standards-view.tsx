import { tr } from '@/i18n'
import { SkeletonContent } from '@/components/ui/skeleton'
// Only the project's additions are edited here; its structure is changed on the structure's own page.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import { type EffectiveStandards, type StandardsAdditions, saveStandardsAdditions } from '@/api/design'
import { type Attempt, attemptFor } from '@/api/command-id'
import { standardsQuery, stageQuery } from '@/api/design'
import { saveStandardsAnswer } from '@/api/design'
import { Button } from '@/components/ui/button'
import { fieldClass as inputClass } from '@/components/ui/input'
import { Nothing, Section } from '../home/section'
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

/** What this project adds on top of its structure. */
export function StandardsView({ projectId }: { projectId: string }) {
  const saved = useQuery(standardsQuery(projectId))
  return <>
    {saved.isPending && <SkeletonContent label={tr('design.loadingTheProjectsAdditions')} layout="form" />}
    {saved.error !== null && <ErrorLine error={saved.error} />}
    {saved.data !== undefined && <Editor key={projectId} projectId={projectId} saved={saved.data} />}
  </>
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
  return <Section title={tr('design.thisProjectsAdditions')}>
    {draft.parts.length === 0 && draft.rules.length === 0 && <Nothing>{tr('design.nothingAddedYetAddARuleThis')}</Nothing>}
    {draft.parts.map((part, index) => <div key={index} className="space-y-2 rounded-xl border border-border bg-card p-4">
      <label className="block space-y-1 text-sm"><span>{tr('design.partName')}</span>
        <input dir="auto" aria-label={tr('design.partName2', { index: index + 1 })} value={part.name} className={inputClass}
          onChange={event => setDraft({ ...draft, parts: draft.parts.map((p, i) => i === index ? { ...p, name: event.target.value } : p) })} />
      </label>
      <label className="block space-y-1 text-sm"><span>{tr('design.owns')}</span>
        <textarea dir="auto" aria-label={tr('design.partOwns', { index: index + 1 })} value={part.owns} className={inputClass}
          onChange={event => setDraft({ ...draft, parts: draft.parts.map((p, i) => i === index ? { ...p, owns: event.target.value } : p) })} />
      </label>
      <Button size="sm" variant="secondary" aria-label={tr('design.removePart', { index: index + 1 })} onClick={() => setDraft({ ...draft, parts: draft.parts.filter((_, i) => i !== index) })}>{tr('design.remove')}</Button>
    </div>)}
    {draft.rules.map((rule, index) => <div key={rule.id} className="space-y-2 rounded-xl border border-border bg-card p-4">
      <p className="text-sm"><bdi dir="auto">{rule.id}</bdi></p>
      <label className="block space-y-1 text-sm"><span>{tr('design.ruleText')}</span>
        <textarea dir="auto" aria-label={tr('design.ruleText2', { ruleId: rule.id })} value={rule.text} className={inputClass}
          onChange={event => setDraft({ ...draft, rules: draft.rules.map((r, i) => i === index ? { ...r, text: event.target.value } : r) })} />
      </label>
      <label className="block space-y-1 text-sm"><span>{tr('design.partsCommaSeparatedEmptyMeansAll')}</span>
        <input dir="auto" aria-label={tr('design.ruleParts', { ruleId: rule.id })} value={rule.partsText} className={inputClass}
          onChange={event => setDraft({ ...draft, rules: draft.rules.map((r, i) => i === index ? { ...r, partsText: event.target.value } : r) })} />
      </label>
      <Button size="sm" variant="secondary" aria-label={tr('design.removeRule', { ruleId: rule.id })} onClick={() => setDraft({ ...draft, rules: draft.rules.filter((_, i) => i !== index) })}>{tr('design.remove')}</Button>
    </div>)}
    <div className="flex gap-2">
      <Button size="sm" variant="secondary" onClick={() => setDraft({ ...draft, parts: [...draft.parts, { name: '', owns: '' }] })}>{tr('design.addPart')}</Button>
      <Button size="sm" variant="secondary" onClick={addRule}>{tr('design.addRule')}</Button>
    </div>
    <div className="flex items-center gap-3">
      <Button size="lg" onClick={submit} disabled={save.isPending || !dirty}>{tr('design.save2')}</Button>
      <span className="text-xs text-muted-foreground">{saved.additions == null ? tr('design.notSavedYet') : tr('design.version2', { number: saved.additions.number })}</span>
    </div>
    {save.error !== null && <ErrorLine error={save.error} />}
  </Section>
}
