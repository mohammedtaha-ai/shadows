import { Rich, tr } from '@/i18n'
import { SkeletonContent } from '@/components/ui/skeleton'
import { Link } from '@tanstack/react-router'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { cn } from 'cn'
import { useRef, useState } from 'react'
import { type Attempt, attemptFor } from '@/api/command-id'
import { editDesign, type DesignEdit, type VisionContent, type VisionItem, type VisionView } from '@/api/design'
import { ApiError } from '@/api/error'
import { visionProposalsQuery, visionQuery } from '@/api/design'
import { threadsQuery } from '@/api/threads'
import { designKeys } from '@/api/design'
import { Button } from '@/components/ui/button'
import { Pencil, Plus, Trash2 } from 'lucide-react'
import { Section } from '../home/section'
import { ErrorLine } from '../error-line'
import { WaitingLink } from './waiting-link'
import { VISION_FIELDS, fieldLabel } from './vision-fields'
function ItemOrigin({projectId,item,titles}: {projectId:string;item:VisionItem;titles:Map<string,string>}) {
  const threadId = item.approved_from
  return <small className="text-xs text-muted-foreground">{threadId === null || threadId === undefined ? tr('design.addedByHand') : <span><Rich text="design.from" parts={{ link: <Link to="/projects/$projectId/threads/$threadId" params={{projectId,threadId}}><bdi>{titles.get(threadId) ?? tr('design.aConversation')}</bdi></Link> }} /></span>}</small>
}
export function VisionEditor({projectId}: {projectId:string}) {
  const vision = useQuery(visionQuery(projectId))
  const proposals = useQuery(visionProposalsQuery(projectId))
  const threads = useQuery(threadsQuery(projectId))
  const pending = proposals.data?.filter(p => p.thread_id !== null && p.status === 'Pending' && !p.outdated) ?? []
  const counts = new Map<string,number>()
  for (const p of pending) if (p.thread_id !== null) counts.set(p.thread_id,(counts.get(p.thread_id) ?? 0)+1)
  const titles = new Map(threads.data?.map(t => [t.id,t.title]))
  return <section className="space-y-6">
    {pending.length > 0 && <aside role="status" className="rounded-xl border border-warning/40 bg-warning/10 px-4 py-3 text-sm">
      <p className="font-medium">{tr('design.proposalsAwait', { count: pending.length })}</p>
      <ul className="mt-1 text-xs text-muted-foreground">{[...counts].map(([threadId,count]) => <li key={threadId}><Link to="/projects/$projectId/threads/$threadId" params={{projectId,threadId}} className="hover:text-foreground hover:underline"><Rich text="design.pendingFrom" values={{ title: titles.get(threadId) ?? tr('design.aConversation'), count }} parts={{ name: <bdi /> }} /></Link></li>)}</ul>
    </aside>}
    <WaitingLink projectId={projectId} kind="vision" />
    {proposals.error !== null && <ErrorLine error={proposals.error} />}
    {vision.isPending && <SkeletonContent label={tr('design.loadingVision')} layout="detail" />}
    {vision.error !== null && <ErrorLine error={vision.error} />}
    {vision.data !== undefined && <Editor key={projectId} projectId={projectId} saved={vision.data} titles={titles} />}
  </section>
}
type ItemOp = Extract<DesignEdit['ops'][number],{kind:'VisionItemAdd'|'VisionItemPut'|'VisionItemRemove'}>
const PROMPTS: Record<keyof VisionContent,string> = {
  purpose:tr('design.whatIsThisFor'), users:tr('design.whoUsesIt'), goals:tr('design.whatMustItDo'), boundaries:tr('design.whatIsItNot'), technical_direction:tr('design.whatShouldItBeBuiltWith'),
}
const emptyDrafts = (): Record<keyof VisionContent,string> => ({purpose:'',users:'',goals:'',boundaries:'',technical_direction:''})
function Editor({projectId,saved,titles}: {projectId:string;saved:VisionView;titles:Map<string,string>}) {
  const client = useQueryClient()
  const [base,setBase] = useState(saved)
  const [drafts,setDrafts] = useState(emptyDrafts)
  const [editing,setEditing] = useState<{id:string;text:string}|null>(null)
  const [conflict,setConflict] = useState(false)
  const [refreshError,setRefreshError] = useState<Error|null>(null)
  const [refreshing,setRefreshing] = useState(false)
  const attempt = useRef<Attempt|null>(null)
  const dirty = editing !== null || Object.values(drafts).some(t => t !== '')
  if (saved.revision > base.revision && !dirty && !conflict) setBase(saved)
  const reload = async (discard:boolean) => {
    setRefreshing(true); setRefreshError(null)
    try {
      const options = visionQuery(projectId)
      // Share the active fetch with SSE refetches rather than canceling the save refresh.
      await client.refetchQueries({...options,type:'active'}, {cancelRefetch:false,throwOnError:true})
      const v = await client.fetchQuery({...options,staleTime:Infinity})
      setBase(v); setConflict(false)
      if (discard) { setEditing(null); setDrafts(emptyDrafts()); attempt.current = null; save.reset() }
    } catch (e) { setRefreshError(e instanceof Error ? e : new Error(String(e))) }
    finally { setRefreshing(false) }
  }
  const save = useMutation({
    mutationFn: (body:DesignEdit) => editDesign(projectId,body),
    onSuccess: async (_result,body) => {
      const op = body.ops[0]
      if (op.kind === 'VisionItemAdd') setDrafts(d => ({...d,[op.field]:''}))
      setEditing(null); attempt.current = null; setConflict(false)
      await client.invalidateQueries({queryKey:designKeys.all(projectId)}, {cancelRefetch:false})
      await reload(false)
    },
    onError: (e) => {
      if (e instanceof ApiError && e.problem.kind === 'daemon' && e.problem.code === 'REVISION_CONFLICT') {
        setConflict(true); void client.invalidateQueries({queryKey:visionQuery(projectId).queryKey})
      }
    },
  })
  const submit = (op:ItemOp) => {
    const request = {expected_revision:base.revision,ops:[op]}
    attempt.current = attemptFor(attempt.current,request)
    save.mutate({...request,command_id:attempt.current.commandId})
  }
  const busy = save.isPending || refreshing
  const needsReload = conflict || saved.revision > base.revision || refreshError !== null
  const locked = busy || editing !== null || conflict || refreshError !== null
  return <div className="space-y-8">
    {needsReload && <div role="status" className="flex flex-wrap items-center gap-3 rounded-xl border border-warning/40 bg-warning/10 px-4 py-3 text-sm">
      <span className="min-w-0 flex-1">{tr('design.changedElsewhereOrRefreshNeededYourUnsaved')}</span>
      <Button size="sm" variant="secondary" onClick={() => void reload(true)} disabled={busy}>{tr('design.reload')}</Button>
    </div>}
    {VISION_FIELDS.map(field => <Section key={field} title={fieldLabel(field)} count={base.content[field].length}>
      <div className="overflow-hidden rounded-xl border border-border bg-card">
        <ul className="divide-y divide-border/70">{base.content[field].map(item => <li key={item.id} className="px-4 py-3">
          {editing?.id === item.id ? <div className="space-y-2">
            <textarea dir="auto" aria-label={tr('design.edit', { itemId: item.id })} value={editing.text} disabled={busy} rows={3}
              onChange={e => setEditing({...editing,text:e.target.value})} className="w-full rounded-lg border border-border bg-input-background p-2.5 text-sm outline-none focus-visible:ring-3 focus-visible:ring-ring/50" />
            <div className="flex gap-2">
              <Button size="sm" onClick={() => submit({kind:'VisionItemPut',id:item.id,text:editing.text})} disabled={busy || conflict || refreshError !== null || editing.text.trim() === ''}>{tr('design.save', { itemId: item.id })}</Button>
              <Button size="sm" variant="ghost" onClick={() => {setEditing(null);attempt.current=null;save.reset()}} disabled={busy}>{tr('design.cancel')}</Button>
            </div>
          </div> : <div className="flex items-start gap-3">
            <div className="min-w-0 flex-1 space-y-1">
              <p className="flex gap-3 text-sm"><span className="w-8 shrink-0 pt-0.5 font-mono text-2xs text-faint-foreground">{item.id}</span><span dir="auto" className="min-w-0 flex-1 whitespace-pre-wrap">{item.text}</span></p>
              <p className="ps-11 leading-none"><ItemOrigin projectId={projectId} item={item} titles={titles} /></p>
            </div>
            <div className="flex shrink-0 gap-0.5">
              <Button size="icon-sm" variant="ghost" title={tr('design.edit2')} className="text-muted-foreground" onClick={() => {setEditing({id:item.id,text:item.text});attempt.current=null;save.reset()}} disabled={locked}><Pencil aria-hidden /><span className="sr-only">{tr('design.edit', { itemId: item.id })}</span></Button>
              <Button size="icon-sm" variant="ghost" title={tr('design.remove')} className="text-muted-foreground hover:text-destructive-foreground" onClick={() => submit({kind:'VisionItemRemove',id:item.id})} disabled={locked}><Trash2 aria-hidden /><span className="sr-only">{tr('design.remove2', { itemId: item.id })}</span></Button>
            </div>
          </div>}
        </li>)}</ul>
        <div className={cn('flex items-center gap-2 bg-muted/30 py-1.5 ps-4 pe-2', base.content[field].length > 0 && 'border-t border-border/70')}>
          <Plus aria-hidden className="size-4 shrink-0 text-faint-foreground" />
          <input dir="auto" aria-label={tr('design.add', { toLowerCase: fieldLabel(field).toLowerCase() })} value={drafts[field]} onChange={e => setDrafts({...drafts,[field]:e.target.value})} disabled={busy}
            onKeyDown={e => {if (e.key === 'Enter' && !e.nativeEvent.isComposing && !locked && drafts[field].trim() !== '') submit({kind:'VisionItemAdd',field,text:drafts[field]})}}
            placeholder={PROMPTS[field]} className="h-8 min-w-0 flex-1 bg-transparent text-sm outline-none placeholder:text-faint-foreground" />
          <Button size="sm" variant="ghost" className={drafts[field].trim() === '' ? 'invisible' : ''} aria-label={tr('design.add3', { field: fieldLabel(field) })} onClick={() => submit({kind:'VisionItemAdd',field,text:drafts[field]})} disabled={locked || drafts[field].trim() === ''}>{tr('design.add2')}</Button>
        </div>
      </div>
    </Section>)}
    {save.error !== null && <ErrorLine error={save.error} />}
    {refreshError !== null && <ErrorLine error={refreshError} />}
  </div>
}
