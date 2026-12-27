// An outcome edit retains local input until explicitly replaced or saved.
import { tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import type { Outcome, OutcomeContent, OutcomeView } from '@/api/design'
import { outcomeQuery, outcomesQuery } from '@/api/design'
import { plansQuery } from '@/api/workflows'
import { Button } from '@/components/ui/button'
import { fieldClass } from '@/components/ui/input'
import { cn } from 'cn'
import { ErrorLine } from '../error-line'
import { Places } from '../intake/places'
import { useOutcomePages } from './use-outcome-pages'
import { type DesignEditorConfig, useDesignEditor } from './use-design-editor'
import { PartReferences } from './part-references'

const EDITOR: DesignEditorConfig<OutcomeView, OutcomeContent> = {
  entityKind: 'Outcome',
  empty: { title: '', intended_result: '', acceptance: [] },
  idOf: view => view.outcome.id,
  contentOf: view => view.outcome.content,
  detailQuery: outcomeQuery,
  listQuery: outcomesQuery,
  contentOp: (id, content, position) => position
    ? { kind: 'OutcomeCreate', id, content, ...position }
    : { kind: 'OutcomePut', id, content },
  relations: {
    read: view => view.parts,
    ops: (id, selected, previous) => [
      ...selected.filter(p => !previous.includes(p)).map(part => (
        { kind: 'OutcomePartPut' as const, outcome: id, part }
      )),
      ...previous.filter(p => !selected.includes(p)).map(part => (
        { kind: 'OutcomePartRemove' as const, outcome: id, part }
      )),
    ],
  },
}

export function OutcomeEditor({ projectId, saved, destination, onCreated }: {
  projectId: string
  saved?: OutcomeView
  destination: Outcome | null
  onCreated?: () => void
}) {
  const plans = useQuery(plansQuery(projectId, true))
  const {
    base, draft, setDraft, linked, setLinked, related: parts, setRelated: setParts,
    moving, setMoving, before, setBefore, id, dirty, newer,
    createRevision, reloading, reloadError, save, submit, reload,
  } = useDesignEditor(EDITOR, { projectId, saved, destination: destination?.id, onCreated })
  return <div className="space-y-4 rounded-xl border border-border bg-card p-4">
    <h3 className="text-sm font-semibold">{base ? tr('design.outcomeDesign') : tr('design.newOutcome')}</h3>
    {saved && <nav aria-label={tr('design.outcomeBreadcrumb')} className="flex flex-wrap gap-2 text-sm">
      <Link to="/projects/$projectId/workspace" params={{ projectId }} search={{ view: 'roadmap' }}>{tr('design.project')}</Link>
      {saved.ancestors.map(p => <Link key={p.id} to="/projects/$projectId/workspace" params={{ projectId }} search={{ view: 'roadmap', outcome: p.id }} dir="auto">/ {p.content.title}</Link>)}
      <span dir="auto">/ {saved.outcome.content.title}</span>
    </nav>}
    {newer && <div role="status">{tr('design.newerOutcomeDataExistsYourUnsavedText')}
      <Button size="sm" variant="secondary" disabled={save.isPending || reloading} onClick={() => void reload()}>{tr('design.reload')}</Button></div>}
    <fieldset disabled={save.isPending || reloading} className="min-w-0 space-y-3">
      <label className="block text-sm">{tr('design.title')}<input aria-label={tr('design.outcomeTitle')} dir="auto" value={draft.title} onChange={e => setDraft({ ...draft, title: e.target.value })} className={cn(fieldClass, 'mt-1')} /></label>
      <label className="block text-sm">{tr('design.intendedResult')}<textarea aria-label={tr('design.outcomeResult')} dir="auto" rows={4} value={draft.intended_result} onChange={e => setDraft({ ...draft, intended_result: e.target.value })} className={cn(fieldClass, 'mt-1')} /></label>
      <label className="block text-sm">{tr('design.acceptanceItemsOnePerLine')}<textarea aria-label={tr('design.outcomeAcceptance')} dir="auto" rows={4} value={draft.acceptance.join('\n')} onChange={e => setDraft({ ...draft, acceptance: e.target.value === '' ? [] : e.target.value.split('\n') })} className={cn(fieldClass, 'mt-1')} /></label>
      {(draft.built_from?.length ?? 0) > 0 && <div className="space-y-1.5">
        <h4 className="text-sm">{tr('design.alreadyWorksReadFrom')}</h4>
        <Places at={draft.built_from!} />
      </div>}
      <PartReferences projectId={projectId} selected={parts} change={setParts} />
      {base && <label className="block text-sm"><input type="checkbox" checked={moving} onChange={e => { setMoving(e.target.checked); setBefore('') }} /> {tr('design.moveOutcomeTo', { destination: destination?.content.title ?? tr('design.roadmapRoot') })}</label>}
      {(moving || !base) && <OutcomeOrder key={destination?.id ?? 'root'} projectId={projectId} parent={destination?.id} id={id} value={before} change={setBefore} />}
      <div className="space-y-1"><h4 className="text-sm">{tr('design.linkedPlansIncludingArchived')}</h4>
        {plans.data?.map(p => <label key={p.plan_id} className="flex gap-2 text-sm"><input type="checkbox" checked={linked.includes(p.plan_id)} onChange={e => setLinked(e.target.checked ? [...linked, p.plan_id].sort() : linked.filter(id => id !== p.plan_id))} />
          <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: p.id }}>{p.title}</Link>{p.plan_state === 'Archived' && <span>{tr('design.archived')}</span>}</label>)}
      </div>
    </fieldset>
    <Button size="sm" onClick={submit} disabled={!draft.title.trim() || !dirty || save.isPending || reloading || (!base && createRevision === undefined)}>{base ? tr('design.saveOutcome') : tr('design.create')}</Button>
    {save.error && <ErrorLine error={save.error} />}{reloadError && <ErrorLine error={reloadError} />}
    {plans.error && <ErrorLine error={plans.error} />}
  </div>
}

function OutcomeOrder({ projectId, parent, id, value, change }: { projectId: string; parent?: string; id: string; value: string; change: (value: string) => void }) {
  const branch = useOutcomePages(projectId, parent)
  return <div><label className="block text-sm">{tr('design.placeBefore')}<select aria-label={tr('design.placeBefore')} className={cn(fieldClass, 'ms-2 w-auto')} value={value} onChange={e => change(e.target.value)}>
    <option value="">{tr('design.endOfBranch')}</option>{branch.items.filter(p => p.id !== id).map(p => <option value={p.id} key={p.id}>{p.content.title}</option>)}
  </select></label>
    {branch.next && <Button size="sm" variant="secondary" disabled={branch.loading} onClick={() => void branch.more()}>{tr('design.moreDestinations')}</Button>}
    {branch.error && <ErrorLine error={branch.error} />}
  </div>
}
