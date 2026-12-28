import { tr, word } from '@/i18n'
import { taskLabel } from '@/api/task-label'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { useScopeBusy, useScopeWrite } from './design-scope'
import { designTargetsQuery, type ScreenScope, type Target, type TargetFilter } from '@/api/design-targets'
import { type PlanningThread } from '@/api/threads'
import { elementsQuery } from '@/api/project-state'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'

export function ScopeList({ targets, remove }: { targets: ScreenScope[]; remove?: (id: string) => void }) {
  return <div className="flex flex-wrap items-center gap-1.5">
    {targets.length === 0 && <span className="text-muted-foreground">{tr('conversation.noTargetsDiscussionOnly')}</span>}
    {targets.map(({ screen, task }) => <span key={screen.id} className="inline-flex items-center gap-1 rounded-md bg-accent/20 px-2 py-1">
      <bdi>{screen.id} · r{screen.revision}</bdi>
      {task && <span title={task.workflow_id}> · v{task.version} {taskLabel(task.task)}</span>}
      {remove && <button type="button" className="px-1 text-base" aria-label={tr('conversation.removeScreen', { screen: screen.id })} onClick={() => remove(screen.id)}>×</button>}
    </span>)}
  </div>
}

function Evidence({ target }: { target: Target }) {
  return <>
    <div className="flex flex-wrap items-center gap-x-2">
      <strong><bdi>{target.name}</bdi> · {target.screen.id}</strong>
      <bdi className="break-all text-muted-foreground">{target.route}</bdi>
    </div>
    <p>{tr('conversation.screenNow', { revision: target.screen.revision })} · {target.built_revision == null ? tr('conversation.screenNotBuilt') : tr('conversation.screenBuilt', { revision: target.built_revision })} · {word(target.build_state)}
      {target.behind && <strong className="text-warning"> {tr('conversation.needsUpdate')}</strong>}</p>
    {target.confirmed && <p>{target.confirmed === 'file_only' ? tr('conversation.verifiedFileOnly') : tr('conversation.verifiedFileAndSymbol')}</p>}
    {target.why && <p dir="auto">{target.why}</p>}
    {target.implemented_files.map((f,i) => <p key={i} className="break-all text-muted-foreground">
      <bdi>{f.file}</bdi> · r{f.revision} {f.symbol_id} {f.symbol_state}
    </p>)}
  </>
}

type Edit = { revision: number; pending: ScreenScope[] }
export function DesignTargets({ projectId, thread, selected, onChange, onEditing, running = false, filters }: {
  projectId: string; thread?: PlanningThread; selected: ScreenScope[]; onChange?: (selection: ScreenScope[]) => void
  onEditing?: (editing: boolean) => void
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
  const choose = (scope: ScreenScope) => {
    const task = filters?.workflow_id && filters.version && filters.task
      ? { workflow_id: filters.workflow_id, version: filters.version, task: filters.task }
      : scope.task
    update([...remove(scope.screen.id), { ...scope, task }])
  }
  const close = () => { onEditing?.(false); setEdit(undefined); setAfter(undefined); setOnlySelected(false); save.reset() }
  const confirm = () => {
    if (!edit || stale || busy || save.isPending) return
    if (onChange) { onChange(pending); close(); return }
    save.mutate({ revision: edit.revision, targets: pending }, { onSuccess: close })
  }
  return <section aria-label={tr('conversation.designTargets')} className="max-h-[45vh] shrink-0 space-y-2 overflow-auto border-b border-border bg-card/50 px-4 py-2 text-xs">
    <div className="flex flex-wrap items-center gap-2">
      <strong>{tr('conversation.designTargets')}</strong>
      <ScopeList targets={selected} />
      {linked ? <span>{tr('conversation.fixedByPlanner')}</span> : !edit && <Button size="sm" variant="outline"
        disabled={busy} onClick={() => { onEditing?.(true); update(selected) }}>{thread ? tr('conversation.editTargets') : tr('conversation.browseScreens')}</Button>}
    </div>
    {edit && <>
      <p className="text-muted-foreground">{tr('conversation.onlySelectedScreensCanBeSavedThe')}</p>
      {stale && <p role="alert">{tr('conversation.selectionChangedInAnotherTabCompareYour')}</p>}
      {save.error && <ErrorLine error={save.error} />}
      <fieldset disabled={save.isPending || busy || stale} className="space-y-2">
        <ScopeList targets={pending} remove={id => update(remove(id))} />
        <div className="flex flex-wrap gap-2">
          <Button size="sm" variant="ghost" aria-pressed={onlySelected} onClick={() => setOnlySelected(v => !v)}>{onlySelected ? tr('conversation.allScreens') : tr('conversation.selectedOnly')}</Button>
          <Button size="sm" variant="ghost" onClick={() => update([])}>{tr('conversation.clearSelection')}</Button>
        </div>
        {page.isPending && <p>{tr('conversation.loadingScreens')}</p>}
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
              {exact ? tr('conversation.remove') : current ? tr('conversation.reselect') : tr('conversation.add')} {t.screen.id}
            </Button> : <p>{t.reason} <Link to="/projects/$projectId/new" params={{ projectId }} className="underline">{tr('conversation.openPlanner')}</Link></p>}
            {t.tasks.map(task => <div key={JSON.stringify(task.ref)} className="flex flex-wrap items-center gap-2">
              <span>{task.state} · v{task.ref.version} {taskLabel(task.ref.task)} · <bdi>{task.title}</bdi> · <bdi>{task.file}</bdi> {task.symbol_id}</span>
              <Button size="sm" variant="ghost" disabled={!t.eligible || full} onClick={() => choose({ screen: t.screen, task: task.ref })}>{tr('conversation.use', { task: taskLabel(task.ref.task) })}</Button>
            </div>)}
          </article>
        })}
        {after && <Button size="sm" variant="ghost" onClick={() => setAfter(undefined)}>{tr('conversation.firstScreens')}</Button>}
        {page.data?.next && <Button size="sm" variant="ghost" onClick={() => setAfter(page.data?.next ?? undefined)}>{tr('conversation.nextScreens')}</Button>}
      </fieldset>
      <div className="sticky bottom-0 flex flex-wrap gap-2 bg-card py-1">
        <Button size="sm" disabled={busy || stale || save.isPending} onClick={confirm}>{tr('conversation.confirmSelection')}</Button>
        <Button size="sm" variant="ghost" disabled={save.isPending} onClick={close}>{tr('conversation.cancel')}</Button>
      </div>
    </>}
  </section>
}
