import { taskLabel } from '@/api/task-label'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { useScopeBusy, useScopeWrite } from './design-scope'
import { designTargetsQuery, type ScreenScope, type Target, type TargetFilter } from '@/api/design-targets'
import { type PlanningThread } from '@/api/threads'
import { elementsQuery } from '@/api/project-state'
import { Button } from '@/components/ui/button'
import { Ltr, useMessages } from '@/i18n'
import { useCoreWords } from '../core-words'
import { ErrorLine } from '../error-line'
import { ReadLine } from '../read-line'
import { conversationMessages } from './conversation-messages'

export function ScopeList({ targets, remove }: { targets: ScreenScope[]; remove?: (id: string) => void }) {
  const t = useMessages(conversationMessages)
  return <div className="flex flex-wrap items-center gap-1.5">
    {targets.length === 0 && <span className="text-muted-foreground">{t('noTargets')}</span>}
    {targets.map(({ screen, task }) => <span key={screen.id} className="inline-flex items-center gap-1 rounded-md bg-accent/20 px-2 py-1">
      <bdi>{screen.id} · r{screen.revision}</bdi>
      {task && <span title={task.workflow_id}> · {t('versionTask', { version: task.version, task: taskLabel(task.task) })}</span>}
      {remove && <button type="button" className="px-1 text-base" aria-label={t('removeScreen', { id: screen.id })} onClick={() => remove(screen.id)}>×</button>}
    </span>)}
  </div>
}

function Evidence({ target }: { target: Target }) {
  const t = useMessages(conversationMessages)
  return <>
    <div className="flex flex-wrap items-center gap-x-2">
      <strong><bdi>{target.name}</bdi> · {target.screen.id}</strong>
      <bdi className="break-all text-muted-foreground">{target.route}</bdi>
    </div>
    <p>{t('currentRevision', { revision: target.screen.revision })} · {target.built_revision == null ? t('noImplementation') : t('implementedRevision', { revision: target.built_revision })} · {target.build_state}
      {target.behind && <strong className="text-warning"> · {t('needsUpdate')}</strong>}</p>
    {target.confirmed && <p>{t('verified')} · {target.confirmed === 'file_only' ? t('fileOnly') : t('fileAndSymbol')}</p>}
    {target.why && <p dir="auto">{target.why}</p>}
    {target.implemented_files.map((f,i) => <p key={i} className="break-all text-muted-foreground">
      <Ltr>{f.file}</Ltr> · r{f.revision} {f.symbol_id} {f.symbol_state}
    </p>)}
  </>
}

type Edit = { revision: number; pending: ScreenScope[] }
export function DesignTargets({ projectId, thread, selected, onChange, onEditing, running = false, filters }: {
  projectId: string; thread?: PlanningThread; selected: ScreenScope[]; onChange?: (selection: ScreenScope[]) => void
  onEditing?: (editing: boolean) => void
  running?: boolean; filters?: TargetFilter
}) {
  const t = useMessages(conversationMessages)
  const core = useCoreWords()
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
  const remove = (id: string) => pending.filter(item => item.screen.id !== id)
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
  return <section aria-label={t('designTargets')} className="max-h-[45vh] shrink-0 space-y-2 overflow-auto border-b border-border bg-card/50 px-4 py-2 text-xs">
    <div className="flex flex-wrap items-center gap-2">
      <strong>{t('designTargets')}</strong>
      <ScopeList targets={selected} />
      {linked ? <span>{t('fixedByPlanner')}</span> : !edit && <Button size="sm" variant="outline"
        disabled={busy} onClick={() => { onEditing?.(true); update(selected) }}>{thread ? t('editTargets') : t('browseScreens')}</Button>}
    </div>
    {edit && <>
      <p className="text-muted-foreground">{t('onlySelectedNote')}</p>
      {stale && <p role="alert">{t('changedElsewhere')}</p>}
      {save.error && <ErrorLine error={save.error} />}
      <fieldset disabled={save.isPending || busy || stale} className="space-y-2">
        <ScopeList targets={pending} remove={id => update(remove(id))} />
        <div className="flex flex-wrap gap-2">
          <Button size="sm" variant="ghost" aria-pressed={onlySelected} onClick={() => setOnlySelected(v => !v)}>{onlySelected ? t('allScreens') : t('selectedOnly')}</Button>
          <Button size="sm" variant="ghost" onClick={() => update([])}>{t('clearSelection')}</Button>
        </div>
        {page.isPending && <p>{t('loadingScreens')}</p>}
        <ReadLine read={[page, elements]} />
        {page.data?.items.filter(item => !onlySelected || pending.some(s => s.screen.id === item.screen.id)).map(target => {
          const content = elements.data?.find(v => v.element.id === target.screen.id && v.element.revision === target.screen.revision)?.element.content
          const current = pending.find(s => s.screen.id === target.screen.id)
          const exact = current?.screen.revision === target.screen.revision
          const full = !current && pending.length >= 32
          return <article key={target.screen.id} className="space-y-1 rounded-lg border border-border p-2">
            <Evidence target={target} />
            {content?.kind === 'screen' && content.leads_to?.map((link, i) => <Link key={i}
              to="/projects/$projectId/state" target="_blank" rel="noopener" params={{ projectId }}
              search={{ view: 'screens', element: link.screen }} className="block text-primary underline">
              <bdi>{link.when}</bdi> → {link.screen}
            </Link>)}
            {target.eligible ? <Button size="sm" variant="outline" disabled={full} aria-pressed={exact}
              onClick={() => exact ? update(remove(target.screen.id)) : choose({ screen: target.screen })}>
              {t(exact ? 'removeButton' : current ? 'reselect' : 'add')} {target.screen.id}
            </Button> : <p>{target.reason == null ? null : core.why(target.reason)} <Link to="/projects/$projectId/new" params={{ projectId }} className="underline">{t('openPlanner')}</Link></p>}
            {target.tasks.map(task => <div key={JSON.stringify(task.ref)} className="flex flex-wrap items-center gap-2">
              <span>{task.state} · {t('versionTask', { version: task.ref.version, task: taskLabel(task.ref.task) })} · <bdi>{task.title}</bdi> · <Ltr>{task.file}</Ltr> {task.symbol_id}</span>
              <Button size="sm" variant="ghost" disabled={!target.eligible || full} onClick={() => choose({ screen: target.screen, task: task.ref })}>{t('useTask', { task: taskLabel(task.ref.task) })}</Button>
            </div>)}
          </article>
        })}
        {after && <Button size="sm" variant="ghost" onClick={() => setAfter(undefined)}>{t('firstScreens')}</Button>}
        {page.data?.next && <Button size="sm" variant="ghost" onClick={() => setAfter(page.data?.next ?? undefined)}>{t('nextScreens')}</Button>}
      </fieldset>
      <div className="sticky bottom-0 flex flex-wrap gap-2 bg-card py-1">
        <Button size="sm" disabled={busy || stale || save.isPending} onClick={confirm}>{t('confirmSelection')}</Button>
        <Button size="sm" variant="ghost" disabled={save.isPending} onClick={close}>{t('cancel')}</Button>
      </div>
    </>}
  </section>
}
