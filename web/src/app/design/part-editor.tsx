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
    {newer && <div role="status">Newer part data exists. Your unsaved text is kept.
      <Button size="sm" variant="secondary" disabled={save.isPending || reloading} onClick={() => void reload()}>Reload</Button></div>}
    <fieldset disabled={save.isPending || reloading} className="min-w-0 space-y-4">
      <label className="block text-sm">Title<input aria-label="Part title" dir="auto" value={draft.title} onChange={e => setDraft({ ...draft, title: e.target.value })} className={cn(fieldClass, 'mt-1')} /></label>
      <label className="block text-sm">What it is responsible for<textarea aria-label="Part responsibility" dir="auto" rows={3} value={draft.responsibility} onChange={e => setDraft({ ...draft, responsibility: e.target.value })} className={cn(fieldClass, 'mt-1')} /></label>
      <div className="grid gap-3 sm:grid-cols-2">
        <label className="block text-sm">Folder<input aria-label="Part folder" dir="ltr"
          value={draft.folder ?? ''} onChange={e => setDraft({...draft,folder:e.target.value})}
          className={cn(fieldClass, 'mt-1')} /></label>
        <label className="block text-sm">Kind<input aria-label="Part kind" dir="auto" list={`${id}-kinds`}
          value={draft.kind ?? ''} onChange={e => setDraft({...draft,kind:e.target.value || null})}
          className={cn(fieldClass, 'mt-1')} /></label>
        <datalist id={`${id}-kinds`}>{standards.data?.base.parts.map(part => <option key={part.name} value={part.name} />)}</datalist>
      </div>
      <div className="space-y-1"><h4 className="text-sm font-medium">Linked plans (including archived)</h4>
        {plans.data?.length === 0 && <p className="text-sm text-muted-foreground">No plans yet.</p>}
        {plans.data?.map(p => <label key={p.plan_id} className="flex gap-2 text-sm"><input type="checkbox" checked={linked.includes(p.plan_id)} onChange={e => setLinked(e.target.checked ? [...linked, p.plan_id].sort() : linked.filter(id => id !== p.plan_id))} />
          <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: p.id }} dir="auto">{p.title}</Link>{p.plan_state === 'Archived' && <span>Archived</span>}</label>)}
      </div>
      <label className="block text-sm">{base ? 'Move to' : 'Inside'}<select aria-label={base ? 'Move part to' : 'Create part in'}
        value={target} onChange={e => {
          setTarget(e.target.value)
          setMoving(base !== undefined && e.target.value !== 'stay')
          setBefore('')
        }} className={cn(fieldClass, 'mt-1')}>
        {base && <option value="stay">Stays where it is</option>}
        <option value="root">Project root</option>
        {places.filter(place => !below(place)).map(place => <option key={place.id} value={place.id}>{place.title}</option>)}
      </select></label>
      {(moving || !base) && <PartOrder key={destination?.id ?? 'root'} projectId={projectId} parent={destination?.id} id={id} value={before} change={setBefore} />}
      {grouping && children.pending && <SkeletonContent label="Loading child parts…" />}
      {grouping && children.error && <ErrorLine error={children.error} />}
      {grouping && children.next && <div className="space-y-2 text-sm">
        <p>Child list is incomplete. Load the remaining parts to inspect grouping.</p>
        <Button size="sm" variant="secondary" disabled={children.loading}
          onClick={() => void children.more()}>Load more child parts</Button>
      </div>}
      {groups.length > 0 && <p className="text-sm text-muted-foreground">Groups: <bdi>{groups.map(child => child.content.title).join(', ')}</bdi></p>}
      {groups.length > 0 || !childScopeKnown ? null : <section className="space-y-2" aria-label="Part layers">
        <h4 className="font-medium">Layers</h4>
        <p id={`${id}-layer-places`} className="text-xs text-muted-foreground">
          Where this layer lives in your stack's own layout, for example backend/app/Domain.
        </p>
        {kind == null && <p className="text-sm text-muted-foreground">Choose a kind to see its layers.</p>}
        {catalog.map(spec => {
          const layer = draft.layers?.find(layer => layer.layer === spec.id)
          if (!spec.required && !layer) return <Button key={spec.id} size="sm" variant="secondary"
            onClick={() => changeLayer({layer:spec.id,place:'',not_used:null})}>Add {spec.id} layer</Button>
          const value = layer ?? {layer:spec.id,place:'',not_used:null}
          const unused = value.not_used != null
          return <div key={spec.id} className="space-y-2 rounded-lg border border-border bg-card p-3 text-sm">
            <p className="font-medium">{spec.id} · {spec.required ? 'required' : 'optional'}</p>
            <p className="text-muted-foreground">{spec.role}</p>
            {spec.required ? <label>Usage<select aria-label={`${spec.id} usage`} value={unused ? 'not-used' : 'used'}
              onChange={e => changeLayer({...value,place:'',not_used:e.target.value === 'not-used' ? '' : null})}
              className={cn(fieldClass, 'ms-2 w-auto')}>
              <option value="used">Used</option><option value="not-used">Not used</option>
            </select></label> : <Button size="sm" variant="ghost" onClick={() => removeLayer(spec.id)}>Remove {spec.id} layer</Button>}
            {unused ? <label className="block">Reason<input aria-label={`${spec.id} reason`} dir="auto"
              value={value.not_used ?? ''} onChange={e => changeLayer({...value,not_used:e.target.value})}
              className={cn(fieldClass, 'mt-1')} /></label>
              : <label className="block">Place<input aria-label={`${spec.id} place`} aria-describedby={`${id}-layer-places`} value={value.place}
                onChange={e => changeLayer({...value,place:e.target.value})}
                className={cn(fieldClass, 'mt-1')} /></label>}
          </div>
        })}
        {offCatalog.map(layer => <div key={layer.layer} className="space-y-2 rounded-lg border border-border bg-card p-3 text-sm">
          <p className="font-medium">{layer.layer} · not in the {kind?.trim() || 'untyped'} catalog</p>
          <p className="break-words text-muted-foreground">{layer.not_used != null ? `Not used: ${layer.not_used}` : layer.place || 'Place not recorded'}</p>
          <Button size="sm" variant="ghost" onClick={() => removeLayer(layer.layer)}>Remove {layer.layer} layer</Button>
        </div>)}
        {standards.isPending && <SkeletonContent label="Loading layer catalog…" />}
        {standards.error && <ErrorLine error={standards.error} />}
      </section>}
      <section className="space-y-2" aria-label="Served vision items"><h4 className="text-sm font-medium">Goals it serves</h4>
        {served.length === 0 && <p className="text-sm text-muted-foreground">No linked items</p>}
        {served.map(id => {
          const text = items.find(i => i.id === id)?.text ?? 'Removed item'
          return <div key={id} className="flex items-center gap-2 rounded-lg border border-border px-2 py-1 text-sm">
            <span className="min-w-0 flex-1 truncate" dir="auto" title={text}>{text}</span>
            <Button size="sm" variant="ghost" aria-label={`Stop serving ${id}`}
              onClick={() => setDraft({...draft,serves:served.filter(i => i !== id)})}>Remove</Button>
          </div>
        })}
        <input type="search" aria-label="Find a goal to serve" placeholder="Search the vision to add one…" dir="auto"
          value={find} onChange={e => setFind(e.target.value)} className={fieldClass} />
        {wanted !== '' && <ul aria-label="Matching goals" className="space-y-1">
          {matches.map(item => <li key={item.id}><button type="button" title={item.text}
            onClick={() => { setDraft({...draft,serves:[...served,item.id]}); setFind('') }}
            className="block w-full truncate rounded-lg px-2 py-1.5 text-start text-sm hover:bg-accent-line/10" dir="auto">{item.text}</button></li>)}
          {matches.length === 0 && <li className="text-sm text-muted-foreground">Nothing matches.</li>}
        </ul>}
        {vision.error && <ErrorLine error={vision.error} />}
      </section>
      <details className="space-y-3 rounded-lg border border-border px-3 py-2">
        <summary className="cursor-pointer text-sm font-medium">Design and contract</summary>
        <label className="block text-sm">Design<textarea aria-label="Part design" dir="auto" rows={5} value={draft.design ?? ''} onChange={e => setDraft({ ...draft, design: e.target.value })} className={cn(fieldClass, 'mt-1')} /></label>
        <label className="block text-sm">Contract header<textarea aria-label="Part contract header" dir="auto"
          value={draft.contract?.header ?? ''} onChange={e => setDraft({...draft,
            contract:{header:e.target.value,rules:draft.contract?.rules ?? []}})}
          className={cn(fieldClass, 'mt-1')} /></label>
        <label className="block text-sm">Contract rule ids<textarea aria-label="Part contract rules"
          value={(draft.contract?.rules ?? []).join('\n')} onChange={e => setDraft({...draft,
            contract:{header:draft.contract?.header ?? '',rules:e.target.value.split('\n')}})}
          className={cn(fieldClass, 'mt-1')} /></label>
      </details>
    </fieldset>
    {(saved?.binding_plans?.length ?? 0) > 0 && <section className="space-y-2">
      <h4 className="text-sm font-medium">Plans adopting this part's contracts</h4>
      {saved?.binding_plans?.map(p => <div key={`${p.workflow_id}:${p.binding.agreement_id}:${p.binding.task}:${p.binding.role}`}
        className="text-sm"><Link to="/projects/$projectId/workflows/$workflowId"
          params={{ projectId, workflowId: p.workflow_id }}>{p.title} · {taskLabel(p.binding.task)}</Link>
        <p>{p.current ? 'Current' : 'Historical'} · {p.plan_state} · {p.binding.role} · contract v{p.binding.version}</p>
      </div>)}
    </section>}
    <div className="sticky -bottom-4 -mx-4 -mb-4 space-y-2 border-t border-border bg-card px-4 py-3">
      <Button size="sm" onClick={submit} disabled={!draft.title.trim() || !dirty || save.isPending || reloading || (!base && createRevision === undefined)}>{base ? 'Save part' : 'Create'}</Button>
      {save.error && <ErrorLine error={save.error} />}{reloadError && <ErrorLine error={reloadError} />}
      {plans.error && <ErrorLine error={plans.error} />}
    </div>
  </div>
}

function PartOrder({ projectId, parent, id, value, change }: { projectId: string; parent?: string; id: string; value: string; change: (value: string) => void }) {
  const branch = usePartPages(projectId, parent)
  return <div><label className="block text-sm">Place before<select aria-label="Place before" className={cn(fieldClass, 'ms-2 w-auto max-w-full')} value={value} onChange={e => change(e.target.value)}>
    <option value="">End of branch</option>{branch.items.filter(p => p.id !== id).map(p => <option value={p.id} key={p.id}>{p.content.title}</option>)}
  </select></label>
    {branch.next && <Button size="sm" variant="secondary" disabled={branch.loading} onClick={() => void branch.more()}>More destinations</Button>}
    {branch.error && <ErrorLine error={branch.error} />}
  </div>
}
