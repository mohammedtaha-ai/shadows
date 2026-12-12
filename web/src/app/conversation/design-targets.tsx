import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useRef, useState } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import { designTargetsQuery, refreshDesignScope, setDesignTargets, type ScreenScope, type Target, type TargetFilter } from '@/api/design-targets'
import { queuedQuery, type PlanningThread } from '@/api/threads'
import { elementsQuery } from '@/api/project-state'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'
import { anchorWriteKey } from './carried-send'

export function ScopeList({ targets, remove }: { targets: ScreenScope[]; remove?: (id: string) => void }) {
  return <div className="flex flex-wrap items-center gap-1.5">
    {targets.length === 0 && <span className="text-muted-foreground">No targets · discussion only</span>}
    {targets.map(({ screen, task }) => <span key={screen.id} className="inline-flex items-center gap-1 rounded-md bg-accent/20 px-2 py-1">
      <bdi>{screen.id} · r{screen.revision}</bdi>
      {task && <span title={task.workflow_id}> · v{task.version} T{task.task}</span>}
      {remove && <button type="button" className="px-1 text-base" aria-label={'Remove ' + screen.id} onClick={() => remove(screen.id)}>×</button>}
    </span>)}
  </div>
}

export function useScopeBusy(threadId: string | undefined, running: boolean) {
  const sending = useIsMutating({ mutationKey: anchorWriteKey(threadId ?? null), exact: true })
  const queue = useQuery({ ...queuedQuery(threadId ?? ''), enabled: !!threadId })
  return running || sending > 0 || (!!threadId && queue.data?.length !== 0)
}

export function useScopeWrite(projectId: string, threadId?: string) {
  const cache = useQueryClient()
  const attempt = useRef<Attempt | null>(null)
  return useMutation({
    mutationFn: ({ revision, targets, suggestion }: { revision: number; targets: ScreenScope[]; suggestion?: string }) => {
      if (!threadId) throw new Error('Missing designer conversation')
      attempt.current = attemptFor(attempt.current, { threadId, revision, targets, suggestion })
      return setDesignTargets(threadId, attempt.current.commandId, revision, targets, suggestion)
    },
    onSettled: () => refreshDesignScope(cache, projectId, threadId),
  })
}

function Evidence({ target }: { target: Target }) {
  return <>
    <div className="flex flex-wrap items-center gap-x-2">
      <strong><bdi>{target.name}</bdi> · {target.screen.id}</strong>
      <bdi className="break-all text-muted-foreground">{target.route}</bdi>
    </div>
    <p>Current r{target.screen.revision} · {target.built_revision == null ? 'No recorded implementation' : 'Implemented r' + target.built_revision} · {target.build_state}
      {target.behind && <strong className="text-warning"> · Needs update</strong>}</p>
    {target.confirmed && <p>Verified · {target.confirmed === 'file_only' ? 'file only' : 'file and symbol'}</p>}
    {target.why && <p dir="auto">{target.why}</p>}
    {target.implemented_files.map((f,i) => <p key={i} className="break-all text-muted-foreground">
      <bdi>{f.file}</bdi> · r{f.revision} {f.symbol_id} {f.symbol_state}
    </p>)}
  </>
}

type Edit = { revision: number; pending: ScreenScope[] }
export function DesignTargets({ projectId, thread, selected, onChange, running = false, filters }: {
  projectId: string; thread?: PlanningThread; selected: ScreenScope[]; onChange?: (selection: ScreenScope[]) => void
  running?: boolean; filters?: TargetFilter
}) {
  const [edit, setEdit] = useState<Edit>()
  const [after, setAfter] = useState<string>()
  const [onlySelected, setOnlySelected] = useState(false)
  const revision = thread?.scope_revision ?? 0
  const linked = !!thread && thread.design_origin !== 'standalone'
  const busy = useScopeBusy(thread?.id, running)
  const save = useScopeWrite(projectId, thread?.id)
  const elements = useQuery({ ...elementsQuery(projectId), enabled: !!edit })
  const page = useQuery({ ...designTargetsQuery(projectId, { ...filters, after }), enabled: !!edit })
  const pending = edit?.pending ?? selected
  const stale = !!edit && edit.revision !== revision
  const remove = (id: string) => pending.filter(t => t.screen.id !== id)
  const update = (next: ScreenScope[]) => setEdit({ revision: edit?.revision ?? revision, pending: next })
  const choose = (scope: ScreenScope) => update([...remove(scope.screen.id), scope])
  const close = () => { setEdit(undefined); setAfter(undefined); setOnlySelected(false); save.reset() }
  const confirm = () => {
    if (!edit || stale || busy || save.isPending) return
    if (onChange) { onChange(pending); close(); return }
    save.mutate({ revision: edit.revision, targets: pending }, { onSuccess: close })
  }
  return <section aria-label="Design targets" className="max-h-[45vh] shrink-0 space-y-2 overflow-auto border-b border-border bg-card/50 px-4 py-2 text-xs">
    <div className="flex flex-wrap items-center gap-2">
      <strong>Design targets</strong>
      <ScopeList targets={selected} />
      {linked ? <span>Fixed by Planner</span> : !edit && <Button size="sm" variant="outline"
        disabled={busy} onClick={() => update(selected)}>{thread ? 'Edit targets' : 'Browse Screens'}</Button>}
    </div>
    {edit && <>
      <p className="text-muted-foreground">Only selected screens can be saved. The designer can read other project screens for styles and navigation.</p>
      {stale && <p role="alert">Selection changed in another tab. Compare your edits below, then cancel and reopen to review.</p>}
      {save.error && <ErrorLine error={save.error} />}
      <fieldset disabled={save.isPending || busy || stale} className="space-y-2">
        <ScopeList targets={pending} remove={id => update(remove(id))} />
        <div className="flex flex-wrap gap-2">
          <Button size="sm" variant="ghost" aria-pressed={onlySelected} onClick={() => setOnlySelected(v => !v)}>{onlySelected ? 'All screens' : 'Selected only'}</Button>
          <Button size="sm" variant="ghost" onClick={() => update([])}>Clear selection</Button>
        </div>
        {page.isPending && <p>Loading screens…</p>}
        {page.error && <ErrorLine error={page.error} />}
        {page.data?.items.filter(t => !onlySelected || pending.some(s => s.screen.id === t.screen.id)).map(t => {
          const content = elements.data?.find(v => v.element.id === t.screen.id && v.element.revision === t.screen.revision)?.element.content
          const current = pending.find(s => s.screen.id === t.screen.id)
          const exact = current?.screen.revision === t.screen.revision
          const full = !current && pending.length >= 32
          return <article key={t.screen.id} className="space-y-1 rounded-lg border border-border p-2">
            <Evidence target={t} />
            {content?.kind === 'screen' && content.leads_to?.map((link, i) => <Link key={i}
              to="/projects/$projectId/state" target="_blank" rel="noopener" params={{ projectId }}
              search={{ view: 'screens', element: link.screen }} className="block text-primary underline">
              <bdi>{link.when}</bdi> → {link.screen}
            </Link>)}
            {t.eligible ? <Button size="sm" variant="outline" disabled={full} aria-pressed={exact}
              onClick={() => exact ? update(remove(t.screen.id)) : choose({ screen: t.screen })}>
              {exact ? 'Remove' : current ? 'Reselect' : 'Add'} {t.screen.id}
            </Button> : <p>{t.reason} <Link to="/projects/$projectId/new" params={{ projectId }} className="underline">Open Planner</Link></p>}
            {t.tasks.map(task => <div key={JSON.stringify(task.ref)} className="flex flex-wrap items-center gap-2">
              <span>{task.state} · v{task.ref.version} T{task.ref.task} · <bdi>{task.title}</bdi> · <bdi>{task.file}</bdi> {task.symbol_id}</span>
              <Button size="sm" variant="ghost" disabled={!t.eligible || full} onClick={() => choose({ screen: t.screen, task: task.ref })}>Use T{task.ref.task}</Button>
            </div>)}
          </article>
        })}
        {after && <Button size="sm" variant="ghost" onClick={() => setAfter(undefined)}>First screens</Button>}
        {page.data?.next && <Button size="sm" variant="ghost" onClick={() => setAfter(page.data?.next ?? undefined)}>Next screens</Button>}
      </fieldset>
      <div className="sticky bottom-0 flex flex-wrap gap-2 bg-card py-1">
        <Button size="sm" disabled={busy || stale || save.isPending} onClick={confirm}>Confirm selection</Button>
        <Button size="sm" variant="ghost" disabled={save.isPending} onClick={close}>Cancel</Button>
      </div>
    </>}
  </section>
}
