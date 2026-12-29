import { Rich, tr, word } from '@/i18n'
import { taskLabel } from '@/api/task-label'
import { SkeletonContent } from '@/components/ui/skeleton'
// A part edit retains local input until explicitly replaced or saved.
import { useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import type { PartContent, PartView } from '@/api/design'
import { partQuery, partsQuery, visionQuery, standardsQuery } from '@/api/design'
import { plansQuery } from '@/api/workflows'
import { Button } from '@/components/ui/button'
import { fieldClass } from '@/components/ui/input'
import { cn } from 'cn'
import { ErrorLine } from '../error-line'
import { usePartPages } from '@/api/design'
import { type DesignEditorConfig, useDesignEditor } from './use-design-editor'

const EDITOR: DesignEditorConfig<PartView, PartContent> = {
  entityKind: 'Part',
  empty: { title: '', responsibility: '', design: '', kind: null, serves:[],folder:'',layers:[],contract:{header:'',rules:[]} },
  idOf: view => view.part.id,
  contentOf: view => view.part.content,
  detailQuery: partQuery,
  listQuery: partsQuery,
  contentOp: (id, content, position) => {
    const cleaned = {...content,folder:content.folder?.trim() ?? '',contract:content.contract
      ? {...content.contract,rules:content.contract.rules.filter(Boolean)} : undefined}
    return position ? {kind:'PartCreate',id,content:cleaned,...position} : {kind:'PartPut',id,content:cleaned}
  },
}

/** A part another can stand under. */
export type Place = { id: string; title: string; parent: string | null }

export function PartEditor({ projectId, saved, places, inside, onCreated }: {
  projectId: string
  saved?: PartView
  /** Every part of the map, to move under or create in. */
  places: Place[]
  /** Where a new part starts; null is the project root. */
  inside: string | null
  onCreated?: () => void
}) {
  // 'stay' leaves a saved part where it is.
  const [target, setTarget] = useState(saved ? 'stay' : inside ?? 'root')
  const destination = places.find(place => place.id === target)
  const plans = useQuery(plansQuery(projectId, true))
  const vision = useQuery(visionQuery(projectId))
  const standards = useQuery(standardsQuery(projectId))
  const children = usePartPages(projectId, saved?.part.id)
  const items = Object.values(vision.data?.content ?? {}).flat()
  const {
    base, draft, setDraft, linked, setLinked,
    moving, setMoving, before, setBefore, id, dirty, newer,
    createRevision, reloading, reloadError, save, submit, reload,
  } = useDesignEditor(EDITOR, { projectId, saved, destination: destination?.id, onCreated })
  const [find, setFind] = useState('')
  const below = (place: Place): boolean => place.id === id
    || places.some(parent => parent.id === place.parent && below(parent))
  const kind = draft.kind
  const catalog = standards.data?.base.parts.find(part => part.name === kind?.trim())?.layers ?? []
  // Core sends no grouping fact: a typed part with a child of its own kind groups it, as the map rules read it.
  const groups = saved && kind != null ? children.items.filter(part => part.content.kind?.trim() === kind.trim()) : []
  const grouping = saved !== undefined && kind != null
  const childScopeKnown = !grouping || (!children.pending && !children.error && !children.next)
  const offCatalog = standards.data ? (draft.layers ?? []).filter(layer => !catalog.some(spec => spec.id === layer.layer)) : []
  const served = draft.serves ?? []
  const wanted = find.trim().toLowerCase()
  const matches = wanted === '' ? [] : items.filter(item => !served.includes(item.id) && `${item.id} ${item.text}`.toLowerCase().includes(wanted)).slice(0, 6)
  const changeLayer = (layer: NonNullable<PartContent['layers']>[number]) => setDraft({
    ...draft, layers: [...(draft.layers ?? []).filter(item => item.layer !== layer.layer), layer],
  })
  const removeLayer = (id: string) => setDraft({...draft, layers: (draft.layers ?? []).filter(layer => layer.layer !== id)})
  return <div className="space-y-4">
    {newer && <div role="status">{tr('design.newerPartDataExistsYourUnsavedText')}
      <Button size="sm" variant="secondary" disabled={save.isPending || reloading} onClick={() => void reload()}>{tr('design.reload')}</Button></div>}
    <fieldset disabled={save.isPending || reloading} className="min-w-0 space-y-4">
      <label className="block text-sm">{tr('design.title')}<input aria-label={tr('design.partTitle')} dir="auto" value={draft.title} onChange={e => setDraft({ ...draft, title: e.target.value })} className={cn(fieldClass, 'mt-1')} /></label>
      <label className="block text-sm">{tr('design.whatItIsResponsibleFor')}<textarea aria-label={tr('design.partResponsibility')} dir="auto" rows={3} value={draft.responsibility} onChange={e => setDraft({ ...draft, responsibility: e.target.value })} className={cn(fieldClass, 'mt-1')} /></label>
      <div className="grid gap-3 sm:grid-cols-2">
        <label className="block text-sm">{tr('design.folder2')}<input aria-label={tr('design.partFolder')} dir="ltr"
          value={draft.folder ?? ''} onChange={e => setDraft({...draft,folder:e.target.value})}
          className={cn(fieldClass, 'mt-1')} /></label>
        <label className="block text-sm">{tr('design.kind2')}<input aria-label={tr('design.partKind')} dir="auto" list={`${id}-kinds`}
          value={draft.kind ?? ''} onChange={e => setDraft({...draft,kind:e.target.value || null})}
          className={cn(fieldClass, 'mt-1')} /></label>
        <datalist id={`${id}-kinds`}>{standards.data?.base.parts.map(part => <option key={part.name} value={part.name} />)}</datalist>
      </div>
      <div className="space-y-1"><h4 className="text-sm font-medium">{tr('design.linkedPlansIncludingArchived')}</h4>
        {plans.data?.length === 0 && <p className="text-sm text-muted-foreground">{tr('design.noPlansYet')}</p>}
        {plans.data?.map(p => <label key={p.plan_id} className="flex gap-2 text-sm"><input type="checkbox" checked={linked.includes(p.plan_id)} onChange={e => setLinked(e.target.checked ? [...linked, p.plan_id].sort() : linked.filter(id => id !== p.plan_id))} />
          <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: p.id }} dir="auto">{p.title}</Link>{p.plan_state === 'Archived' && <span>{tr('design.archived')}</span>}</label>)}
      </div>
      <label className="block text-sm">{base ? tr('design.moveTo') : tr('design.inside')}<select aria-label={base ? tr('design.movePartTo') : tr('design.createPartIn')}
        value={target} onChange={e => {
          setTarget(e.target.value)
          setMoving(base !== undefined && e.target.value !== 'stay')
          setBefore('')
        }} className={cn(fieldClass, 'mt-1')}>
        {base && <option value="stay">{tr('design.staysWhereItIs')}</option>}
        <option value="root">{tr('design.projectRoot')}</option>
        {places.filter(place => !below(place)).map(place => <option key={place.id} value={place.id}>{place.title}</option>)}
      </select></label>
      {(moving || !base) && <PartOrder key={destination?.id ?? 'root'} projectId={projectId} parent={destination?.id} id={id} value={before} change={setBefore} />}
      {grouping && children.pending && <SkeletonContent label={tr('design.loadingChildParts')} />}
      {grouping && children.error && <ErrorLine error={children.error} />}
      {grouping && children.next && <div className="space-y-2 text-sm">
        <p>{tr('design.childListIsIncompleteLoadTheRemaining')}</p>
        <Button size="sm" variant="secondary" disabled={children.loading}
          onClick={() => void children.more()}>{tr('design.loadMoreChildParts')}</Button>
      </div>}
      {groups.length > 0 && <p className="text-sm text-muted-foreground"><Rich text="design.groups" values={{ map: groups.map(child => child.content.title).join(', ') }} parts={{ bdi: <bdi /> }} /></p>}
      {groups.length > 0 || !childScopeKnown ? null : <section className="space-y-2" aria-label={tr('design.partLayers')}>
        <h4 className="font-medium">{tr('design.layers2')}</h4>
        <p id={`${id}-layer-places`} className="text-xs text-muted-foreground">
          {tr('design.whereThisLayerLivesInYourStacks')}
        </p>
        {kind == null && <p className="text-sm text-muted-foreground">{tr('design.chooseAKindToSeeItsLayers')}</p>}
        {catalog.map(spec => {
          const layer = draft.layers?.find(layer => layer.layer === spec.id)
          if (!spec.required && !layer) return <Button key={spec.id} size="sm" variant="secondary"
            onClick={() => changeLayer({layer:spec.id,place:'',not_used:null})}>{tr('design.addLayer', { specId: spec.id })}</Button>
          const value = layer ?? {layer:spec.id,place:'',not_used:null}
          const unused = value.not_used != null
          return <div key={spec.id} className="space-y-2 rounded-lg border border-border bg-card p-3 text-sm">
            <p className="font-medium">{spec.id} · {spec.required ? 'required' : 'optional'}</p>
            <p className="text-muted-foreground">{spec.role}</p>
            {spec.required ? <label>{tr('design.usage')}<select aria-label={tr('design.usage2', { specId: spec.id })} value={unused ? 'not-used' : 'used'}
              onChange={e => changeLayer({...value,place:'',not_used:e.target.value === 'not-used' ? '' : null})}
              className={cn(fieldClass, 'ms-2 w-auto')}>
              <option value="used">{tr('design.used')}</option><option value="not-used">{tr('design.notUsed2')}</option>
            </select></label> : <Button size="sm" variant="ghost" onClick={() => removeLayer(spec.id)}>{tr('design.removeLayer', { specId: spec.id })}</Button>}
            {unused ? <label className="block">{tr('design.reason')}<input aria-label={tr('design.reason2', { specId: spec.id })} dir="auto"
              value={value.not_used ?? ''} onChange={e => changeLayer({...value,not_used:e.target.value})}
              className={cn(fieldClass, 'mt-1')} /></label>
              : <label className="block">{tr('design.place')}<input aria-label={tr('design.place2', { specId: spec.id })} aria-describedby={`${id}-layer-places`} value={value.place}
                onChange={e => changeLayer({...value,place:e.target.value})}
                className={cn(fieldClass, 'mt-1')} /></label>}
          </div>
        })}
        {offCatalog.map(layer => <div key={layer.layer} className="space-y-2 rounded-lg border border-border bg-card p-3 text-sm">
          <p className="font-medium">{tr('design.notInCatalog', { layer: layer.layer, kind: kind?.trim() || tr('design.untyped') })}</p>
          <p className="break-words text-muted-foreground">{layer.not_used != null ? tr('design.notUsed', { not_used: layer.not_used }) : layer.place || tr('design.placeNotRecorded')}</p>
          <Button size="sm" variant="ghost" onClick={() => removeLayer(layer.layer)}>{tr('design.removeLayer2', { layer: layer.layer })}</Button>
        </div>)}
        {standards.isPending && <SkeletonContent label={tr('design.loadingLayerCatalog')} />}
        {standards.error && <ErrorLine error={standards.error} />}
      </section>}
      <section className="space-y-2" aria-label={tr('design.servedVisionItems')}><h4 className="text-sm font-medium">{tr('design.goalsItServes')}</h4>
        {served.length === 0 && <p className="text-sm text-muted-foreground">{tr('design.noLinkedItems')}</p>}
        {served.map(id => {
          const text = items.find(i => i.id === id)?.text ?? tr('design.removedItem')
          return <div key={id} className="flex items-center gap-2 rounded-lg border border-border px-2 py-1 text-sm">
            <span className="min-w-0 flex-1 truncate" dir="auto" title={text}>{text}</span>
            <Button size="sm" variant="ghost" aria-label={tr('design.stopServing', { id })}
              onClick={() => setDraft({...draft,serves:served.filter(i => i !== id)})}>{tr('design.remove')}</Button>
          </div>
        })}
        <input type="search" aria-label={tr('design.findAGoalToServe')} placeholder={tr('design.searchTheVisionToAddOne')} dir="auto"
          value={find} onChange={e => setFind(e.target.value)} className={fieldClass} />
        {wanted !== '' && <ul aria-label={tr('design.matchingGoals')} className="space-y-1">
          {matches.map(item => <li key={item.id}><button type="button" title={item.text}
            onClick={() => { setDraft({...draft,serves:[...served,item.id]}); setFind('') }}
            className="block w-full truncate rounded-lg px-2 py-1.5 text-start text-sm hover:bg-accent-line/10" dir="auto">{item.text}</button></li>)}
          {matches.length === 0 && <li className="text-sm text-muted-foreground">{tr('design.nothingMatches')}</li>}
        </ul>}
        {vision.error && <ErrorLine error={vision.error} />}
      </section>
      <details className="space-y-3 rounded-lg border border-border px-3 py-2">
        <summary className="cursor-pointer text-sm font-medium">{tr('design.designAndContract')}</summary>
        <label className="block text-sm">{tr('design.design')}<textarea aria-label={tr('design.partDesign')} dir="auto" rows={5} value={draft.design ?? ''} onChange={e => setDraft({ ...draft, design: e.target.value })} className={cn(fieldClass, 'mt-1')} /></label>
        <label className="block text-sm">{tr('design.contractHeader')}<textarea aria-label={tr('design.partContractHeader')} dir="auto"
          value={draft.contract?.header ?? ''} onChange={e => setDraft({...draft,
            contract:{header:e.target.value,rules:draft.contract?.rules ?? []}})}
          className={cn(fieldClass, 'mt-1')} /></label>
        <label className="block text-sm">{tr('design.contractRuleIds')}<textarea aria-label={tr('design.partContractRules')}
          value={(draft.contract?.rules ?? []).join('\n')} onChange={e => setDraft({...draft,
            contract:{header:draft.contract?.header ?? '',rules:e.target.value.split('\n')}})}
          className={cn(fieldClass, 'mt-1')} /></label>
      </details>
    </fieldset>
    {(saved?.binding_plans?.length ?? 0) > 0 && <section className="space-y-2">
      <h4 className="text-sm font-medium">{tr('design.plansAdoptingThisPartsContracts')}</h4>
      {saved?.binding_plans?.map(p => <div key={`${p.workflow_id}:${p.binding.agreement_id}:${p.binding.task}:${p.binding.role}`}
        className="text-sm"><Link to="/projects/$projectId/workflows/$workflowId"
          params={{ projectId, workflowId: p.workflow_id }}>{p.title} · {taskLabel(p.binding.task)}</Link>
        <p>{p.current ? tr('design.currentContractV', { plan_state: word(p.plan_state), role: word(p.binding.role), version: p.binding.version }) : tr('design.historicalContractV', { plan_state: word(p.plan_state), role: word(p.binding.role), version: p.binding.version })}</p>
      </div>)}
    </section>}
    <div className="sticky bottom-0 space-y-2 border-t border-border bg-card py-3">
      <Button size="sm" onClick={submit} disabled={!draft.title.trim() || !dirty || save.isPending || reloading || (!base && createRevision === undefined)}>{base ? tr('design.savePart') : tr('design.create')}</Button>
      {save.error && <ErrorLine error={save.error} />}{reloadError && <ErrorLine error={reloadError} />}
      {plans.error && <ErrorLine error={plans.error} />}
    </div>
  </div>
}

function PartOrder({ projectId, parent, id, value, change }: { projectId: string; parent?: string; id: string; value: string; change: (value: string) => void }) {
  const branch = usePartPages(projectId, parent)
  return <div><label className="block text-sm">{tr('design.placeBefore')}<select aria-label={tr('design.placeBefore')} className={cn(fieldClass, 'ms-2 w-auto max-w-full')} value={value} onChange={e => change(e.target.value)}>
    <option value="">{tr('design.endOfBranch')}</option>{branch.items.filter(p => p.id !== id).map(p => <option value={p.id} key={p.id}>{p.content.title}</option>)}
  </select></label>
    {branch.next && <Button size="sm" variant="secondary" disabled={branch.loading} onClick={() => void branch.more()}>{tr('design.moreDestinations')}</Button>}
    {branch.error && <ErrorLine error={branch.error} />}
  </div>
}
