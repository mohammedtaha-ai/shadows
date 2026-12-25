import { taskLabel } from '@/api/task-label'
import { SkeletonContent } from '@/components/ui/skeleton'
// A part edit retains local input until explicitly replaced or saved.
import { useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import type { Part, PartContent, PartView } from '@/api/design'
import { partQuery, partsQuery, visionQuery, standardsQuery } from '@/api/design'
import { plansQuery } from '@/api/workflows'
import { Button } from '@/components/ui/button'
import { fieldClass } from '@/components/ui/input'
import { cn } from 'cn'
import { ErrorLine } from '../error-line'
import { ReadLine } from '../read-line'
import { usePartPages } from '@/api/design'
import { type DesignEditorConfig, useDesignEditor } from './use-design-editor'
import { MapPartDetails } from './map-part-details'
import { useMessages } from '@/i18n'
import { designMessages } from '../design-messages'

const FIELD_TEXT = {
  responsibility: ['fieldResponsibility', 'partResponsibility'],
  design: ['fieldDesign', 'partDesignField'],
  kind: ['fieldKind', 'partKind'],
} as const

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

export function PartEditor({ projectId, saved, destination, onCreated }: {
  projectId: string
  saved?: PartView
  destination: Part | null
  onCreated?: () => void
}) {
  const t = useMessages(designMessages)
  const plans = useQuery(plansQuery(projectId, true))
  const vision = useQuery(visionQuery(projectId))
  const standards = useQuery(standardsQuery(projectId))
  const children = usePartPages(projectId, saved?.part.id)
  const items = Object.values(vision.data?.content ?? {}).flat()
  const {
    base, draft, setDraft, linked, setLinked,
    moving, setMoving, before, setBefore, id, dirty, newer,
    createRevision, reloading, reloadError, save, submit, reload, root,
  } = useDesignEditor(EDITOR, { projectId, saved, destination: destination?.id, onCreated })
  const [adding, setAdding] = useState('')
  const kind = draft.kind
  const catalog = standards.data?.base.parts.find(part => part.name === kind?.trim())?.layers ?? []
  // Core sends no grouping fact: a typed part with a child of its own kind groups it, as the map rules read it.
  const groups = saved && kind != null ? children.items.filter(part => part.content.kind?.trim() === kind.trim()) : []
  const grouping = saved !== undefined && kind != null
  const childScopeKnown = !grouping || (!children.pending && !children.error && !children.next)
  const offCatalog = standards.data ? (draft.layers ?? []).filter(layer => !catalog.some(spec => spec.id === layer.layer)) : []
  const served = draft.serves ?? []
  const unserved = items.filter(item => !served.includes(item.id))
  const changeLayer = (layer: NonNullable<PartContent['layers']>[number]) => setDraft({
    ...draft, layers: [...(draft.layers ?? []).filter(item => item.layer !== layer.layer), layer],
  })
  const removeLayer = (id: string) => setDraft({...draft, layers: (draft.layers ?? []).filter(layer => layer.layer !== id)})
  return <div className="space-y-4 rounded-xl border border-border bg-card p-4">
    <h3 className="text-sm font-semibold">{base ? t('partDesign') : t('newPart')}</h3>
    {saved && <nav aria-label={t('partBreadcrumb')} className="flex flex-wrap gap-2 text-sm">
      <Link to="/projects/$projectId/workspace" params={{ projectId }} search={{ view: 'map' }}>{t('project')}</Link>
      {saved.ancestors.map(p => <Link key={p.id} to="/projects/$projectId/workspace" params={{ projectId }} search={{ view: 'map', part: p.id }}>/ <bdi>{p.content.title}</bdi></Link>)}
      <span>/ <bdi>{saved.part.content.title}</bdi></span>
    </nav>}
    {newer && <div role="status">{t('newerPart')}
      <Button size="sm" variant="secondary" disabled={save.isPending || reloading} onClick={() => void reload()}>{t('reload')}</Button></div>}
    <fieldset disabled={save.isPending || reloading} className="min-w-0 space-y-3">
      <label className="block text-sm">{t('title')}<input aria-label={t('partTitle')} dir="auto" value={draft.title} onChange={e => setDraft({ ...draft, title: e.target.value })} className={cn(fieldClass, 'mt-1')} /></label>
      {(['responsibility', 'design', 'kind'] as const).map(field => <label key={field} className="block text-sm capitalize">{t(FIELD_TEXT[field][0])}
        <textarea aria-label={t(FIELD_TEXT[field][1])} dir="auto" rows={field === 'design' ? 5 : 2} value={draft[field] ?? ''} onChange={e => setDraft({ ...draft, [field]: field === 'kind' ? e.target.value || null : e.target.value })} className={cn(fieldClass, 'mt-1')} /></label>)}
      <section className="space-y-2" aria-label={t('servedVisionItems')}><h4 className="text-sm font-medium">{t('servedVisionItems')}</h4>
        {served.length === 0 && <p className="text-sm text-muted-foreground">{t('noLinkedItems')}</p>}
        {served.map(id => <div key={id} className="flex items-center gap-2 text-sm">
          <span className="shrink-0 self-start font-medium">{id}</span>
          <span className="min-w-0 flex-1" dir="auto">{items.find(i => i.id === id)?.text ?? t('removedItem')}</span>
          <Button size="sm" variant="ghost" aria-label={t('stopServing', { id })}
            onClick={() => setDraft({...draft,serves:served.filter(i => i !== id)})}>{t('remove')}</Button>
        </div>)}
        {unserved.length > 0 && <div className="flex flex-wrap items-center gap-2 text-sm">
          <select aria-label={t('visionItemToServe')} value={adding} onChange={e => setAdding(e.target.value)}
            className={cn(fieldClass, 'min-w-0 flex-1')}>
            <option value="">{t('chooseVisionItem')}</option>
            {unserved.map(item => <option key={item.id} value={item.id}>{item.id} · {item.text}</option>)}
          </select>
          <Button size="sm" variant="secondary" disabled={!adding}
            onClick={() => { setDraft({...draft,serves:[...served,adding]}); setAdding('') }}>{t('add')}</Button>
        </div>}
        <ReadLine read={vision} />
      </section>
      <label className="block text-sm">{t('folder')}<input aria-label={t('partFolder')} dir="ltr"
        value={draft.folder ?? ''} onChange={e => setDraft({...draft,folder:e.target.value})}
        className={cn(fieldClass, 'mt-1')} /></label>
      {grouping && children.pending && <SkeletonContent label={t('loadingChildParts')} />}
      {grouping && children.error && <ErrorLine error={children.error} onRetry={children.again} />}
      {grouping && children.next && <div className="space-y-2 text-sm">
        <p>{t('childListIncomplete')}</p>
        <Button size="sm" variant="secondary" disabled={children.loading}
          onClick={() => void children.more()}>{t('loadMoreChildParts')}</Button>
      </div>}
      {groups.length > 0 || !childScopeKnown ? null : <section className="space-y-2" aria-label={t('partLayers')}>
        <h4 className="font-medium">{t('layers')}</h4>
        <p id={`${id}-layer-places`} className="text-xs text-muted-foreground">
          {t('layerPlacesHelp')}
        </p>
        {kind == null && <p className="text-sm text-muted-foreground">{t('chooseKindForLayers')}</p>}
        {catalog.map(spec => {
          const layer = draft.layers?.find(layer => layer.layer === spec.id)
          if (!spec.required && !layer) return <Button key={spec.id} size="sm" variant="secondary"
            onClick={() => changeLayer({layer:spec.id,place:'',not_used:null})}>{t('addLayer', { id: spec.id })}</Button>
          const value = layer ?? {layer:spec.id,place:'',not_used:null}
          const unused = value.not_used != null
          return <div key={spec.id} className="space-y-2 rounded-lg border border-border bg-card p-3 text-sm">
            <p className="font-medium">{t(spec.required ? 'layerRequired' : 'layerOptional', { id: spec.id })}</p>
            <p className="text-muted-foreground">{spec.role}</p>
            {spec.required ? <label>{t('usage')}<select aria-label={t('layerUsage', { id: spec.id })} value={unused ? 'not-used' : 'used'}
              onChange={e => changeLayer({...value,place:'',not_used:e.target.value === 'not-used' ? '' : null})}
              className={cn(fieldClass, 'ms-2 w-auto')}>
              <option value="used">{t('used')}</option><option value="not-used">{t('notUsed')}</option>
            </select></label> : <Button size="sm" variant="ghost" onClick={() => removeLayer(spec.id)}>{t('removeLayer', { id: spec.id })}</Button>}
            {unused ? <label className="block">{t('reason')}<input aria-label={t('layerReason', { id: spec.id })} dir="auto"
              value={value.not_used ?? ''} onChange={e => changeLayer({...value,not_used:e.target.value})}
              className={cn(fieldClass, 'mt-1')} /></label>
              : <label className="block">{t('place')}<input aria-label={t('layerPlace', { id: spec.id })} aria-describedby={`${id}-layer-places`} dir="ltr" value={value.place}
                onChange={e => changeLayer({...value,place:e.target.value})}
                className={cn(fieldClass, 'mt-1')} /></label>}
          </div>
        })}
        {offCatalog.map(layer => <div key={layer.layer} className="space-y-2 rounded-lg border border-border bg-card p-3 text-sm">
          <p className="font-medium">{t('notInCatalog', { layer: layer.layer, kind: kind?.trim() || t('untyped') })}</p>
          <p className="break-words text-muted-foreground">{layer.not_used != null ? t('notUsedReason', { reason: layer.not_used }) : layer.place || t('placeNotRecorded')}</p>
          <Button size="sm" variant="ghost" onClick={() => removeLayer(layer.layer)}>{t('removeLayer', { id: layer.layer })}</Button>
        </div>)}
        {standards.isPending && <SkeletonContent label={t('loadingLayerCatalog')} />}
        <ReadLine read={standards} />
      </section>}
      <label className="block text-sm">{t('contractHeader')}<textarea aria-label={t('partContractHeader')} dir="auto"
        value={draft.contract?.header ?? ''} onChange={e => setDraft({...draft,
          contract:{header:e.target.value,rules:draft.contract?.rules ?? []}})}
        className={cn(fieldClass, 'mt-1')} /></label>
      <label className="block text-sm">{t('contractRuleIds')}<textarea aria-label={t('partContractRules')} dir="ltr"
        value={(draft.contract?.rules ?? []).join('\n')} onChange={e => setDraft({...draft,
          contract:{header:draft.contract?.header ?? '',rules:e.target.value.split('\n')}})}
        className={cn(fieldClass, 'mt-1')} /></label>
      <MapPartDetails content={draft} projectId={projectId}
        groups={groups.map(child => ({title:child.content.title,part:child.id}))} />
      {base && <label className="block text-sm"><input type="checkbox" checked={moving} onChange={e => { setMoving(e.target.checked); setBefore('') }} /> {t('movePartTo', { destination: destination?.content.title ?? t('projectRoot') })}</label>}
      {(moving || !base) && <PartOrder key={destination?.id ?? 'root'} projectId={projectId} parent={destination?.id} id={id} value={before} change={setBefore} />}
      <div className="space-y-1"><h4 className="text-sm">{t('linkedPlans')}</h4>
        {plans.data?.map(p => <label key={p.plan_id} className="flex gap-2 text-sm"><input type="checkbox" checked={linked.includes(p.plan_id)} onChange={e => setLinked(e.target.checked ? [...linked, p.plan_id].sort() : linked.filter(id => id !== p.plan_id))} />
          <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: p.id }}>{p.title}</Link>{p.plan_state === 'Archived' && <span>{t('archived')}</span>}</label>)}
      </div>
    </fieldset>
    {(saved?.binding_plans?.length ?? 0) > 0 && <section className="space-y-2">
      <h4 className="text-sm font-medium">{t('plansAdopting')}</h4>
      {saved?.binding_plans?.map(p => <div key={`${p.workflow_id}:${p.binding.agreement_id}:${p.binding.task}:${p.binding.role}`}
        className="text-sm"><Link to="/projects/$projectId/workflows/$workflowId"
          params={{ projectId, workflowId: p.workflow_id }}>{p.title} · {taskLabel(p.binding.task)}</Link>
        <p>{p.current ? t('current') : t('historical')} · {p.plan_state} · {p.binding.role} · {t('contractVersion', { version: p.binding.version })}</p>
      </div>)}
    </section>}
    <Button size="sm" onClick={submit} disabled={!draft.title.trim() || !dirty || save.isPending || reloading || (!base && createRevision === undefined)}>{base ? t('savePart') : t('create')}</Button>
    {!base && createRevision === undefined && root.error && <ReadLine read={root} unread={t('createUnread')} />}
    {save.error && <ErrorLine error={save.error} />}{reloadError && <ErrorLine error={reloadError} />}
    <ReadLine read={plans} unread={t('linkablePlansUnread')} />
  </div>
}

function PartOrder({ projectId, parent, id, value, change }: { projectId: string; parent?: string; id: string; value: string; change: (value: string) => void }) {
  const t = useMessages(designMessages)
  const branch = usePartPages(projectId, parent)
  return <div><label className="block text-sm">{t('placeBefore')}<select aria-label={t('placeBefore')} className={cn(fieldClass, 'ms-2 w-auto max-w-full')} value={value} onChange={e => change(e.target.value)}>
    <option value="">{t('endOfBranch')}</option>{branch.items.filter(p => p.id !== id).map(p => <option value={p.id} key={p.id}>{p.content.title}</option>)}
  </select></label>
    {branch.next && <Button size="sm" variant="secondary" disabled={branch.loading} onClick={() => void branch.more()}>{t('moreDestinations')}</Button>}
    {branch.error && <ErrorLine error={branch.error} onRetry={branch.again} />}
  </div>
}
