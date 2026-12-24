// A task adopts an exact Agreed contract; retry retains its command until the read succeeds.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useRef, useState } from 'react'
import { type Plan, type PlanOp, editBindings, getPlan } from '@/api/workflows'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'
import { operations as documentOperations } from './agreement-document'
import { agreementKeys, agreementsQuery, agreementQuery } from '@/api/agreements'
import { partQuery } from '@/api/design'
import { workflowKeys, savePlanAnswer } from '@/api/workflows'
import { designKeys } from '@/api/design'
import { Ltr, useMessages } from '@/i18n'
import { agreementsMessages, roleText, stateText } from './messages'
export function BindingEditor({ plan, task }: { plan: Plan; task: number }) {
  const t = useMessages(agreementsMessages)
  const client = useQueryClient()
  const [id, setId] = useState('')
  const [version, setVersion] = useState(1)
  const [party, setParty] = useState('')
  const [operations, setOperations] = useState<string[]>([])
  const pending = useRef<{ id: string; revision: number; ops: PlanOp[] } | null>(null)
  const list = useQuery(agreementsQuery(plan.project_id))
  const selected = useQuery({ ...agreementQuery(plan.project_id, id, version), enabled: !!id })
  const save = useMutation({ mutationFn: async (ops: PlanOp[]) => {
    pending.current ??= { id: crypto.randomUUID(), revision: plan.revision, ops }
    const request = pending.current
    await editBindings(plan.id, request.id, request.revision, request.ops)
    return getPlan(plan.id)
  }, onSuccess: async p => {
    pending.current = null
    await savePlanAnswer(client, p)
    void client.invalidateQueries({ queryKey: workflowKeys.all() })
    void client.invalidateQueries({ queryKey: agreementKeys.versions(plan.project_id) })
    void client.invalidateQueries({ queryKey: designKeys.all(plan.project_id) })
  } })
  const readonly = plan.state !== 'Draft' || plan.plan_state === 'Archived'
  const locked = readonly || save.isPending || save.isError
  const declared = selected.data?.content.parties.find(p => `${p.part_id}:${p.role}` === party)
  const choices = documentOperations(selected.data?.content.openapi)
  return <section className="mt-4 space-y-2 border-t border-border pt-3">
    <h3>{t('sharedContracts')}</h3>
    {list.isError && <ErrorLine error={list.error} />}
    {(plan.bindings ?? []).filter(b => b.task === task).map(b => <div key={`${b.agreement_id}:${b.role}`}>
      <Link to="/projects/$projectId/agreements" params={{ projectId: plan.project_id }}
        search={{ agreement: b.agreement_id, version: b.version }}>{list.data?.find(v =>
          v.agreement_id === b.agreement_id)?.content.capability ?? t('contractFallback')} · {roleText(t, b.role)} · v{b.version}</Link>
      <PinnedOperations projectId={plan.project_id} binding={b} />
      {(list.data?.find(v => v.agreement_id === b.agreement_id)?.version ?? b.version) > b.version &&
        <p className="text-xs">{t(list.data?.find(v => v.agreement_id === b.agreement_id)?.state === 'Draft'
          ? 'newerProposal' : 'newerAgreed', { version: b.version })}</p>}
      {!readonly && <Button size="sm" variant="outline" disabled={locked} onClick={() => save.mutate([
        { op: 'binding_remove', task, agreement_id: b.agreement_id, role: b.role },
      ])}>{t('removeBinding')}</Button>}
    </div>)}
    {readonly ? <p className="text-xs">{plan.plan_state === 'Archived' ? t('unarchiveFirst') :
      t('continueToDraft')}</p> : <fieldset disabled={locked} className="space-y-2">
      <select className="w-full" aria-label={t('agreementLabel')} value={id} onChange={e => { setId(e.target.value); setParty(''); setOperations([]) }}>
        <option value="">{t('chooseContract')}</option>{list.data?.map(v => <option key={v.agreement_id}
          value={v.agreement_id}>{v.content.capability}</option>)}</select>
      <label>{t('exactVersion')}<input className="w-16" dir="ltr" aria-label={t('agreementVersion')} type="number" min={1}
        value={version} onChange={e => { setVersion(Number(e.target.value)); setParty(''); setOperations([]) }} /></label>
      {selected.isError && <ErrorLine error={selected.error} />}
      {selected.data && <>
        <p>{stateText(t, selected.data.state)} v{selected.data.version}</p>
        <select className="w-full" aria-label={t('participantRole')} value={party} onChange={e => setParty(e.target.value)}>
          <option value="">{t('chooseParticipant')}</option>{selected.data.content.parties.map(p =>
            <PartyOption key={`${p.part_id}:${p.role}`} projectId={plan.project_id} id={p.part_id} role={p.role} />)}</select>
        {choices.map(op => <label key={op.key} className="block text-xs"><input type="checkbox"
          checked={operations.includes(op.key)} onChange={e => setOperations(e.target.checked
            ? [...operations, op.key] : operations.filter(n => n !== op.key))} /> <Ltr>{op.label}</Ltr></label>)}
        <Button size="sm" disabled={selected.data.state !== 'Agreed' || !declared || operations.length === 0}
          onClick={() => { if (declared) save.mutate([{ op: 'binding_put', binding: {
            task, agreement_id: id, version, part_id: declared.part_id, role: declared.role, operations,
          } }]) }}>{t('adoptExact')}</Button>
      </>}
    </fieldset>}
    {save.isError && <><ErrorLine error={save.error} /><Button variant="outline" size="sm"
      onClick={() => save.mutate(pending.current?.ops ?? [])}>{t('retrySame')}</Button>
      <Button variant="outline" size="sm" onClick={() => {
        pending.current = null; save.reset(); void client.invalidateQueries({ queryKey: workflowKeys.all() })
      }}>{t('reloadBinding')}</Button></>}
  </section>
}
function PartyOption({ projectId, id, role }: { projectId: string; id: string; role: string }) {
  const t = useMessages(agreementsMessages)
  const part = useQuery(partQuery(projectId, id))
  return <option value={`${id}:${role}`} disabled={part.isError || part.isPending}
    aria-label={part.isPending ? t('partLoadingRole', { role: roleText(t, role) }) : undefined}>
    {roleText(t, role)} · {part.data?.part.content.title ?? (part.isError ? t('partUnavailable') : '…')}
  </option>
}
function PinnedOperations({ projectId, binding }: { projectId: string; binding: NonNullable<Plan['bindings']>[number] }) {
  const t = useMessages(agreementsMessages)
  const version = useQuery(agreementQuery(projectId, binding.agreement_id, binding.version))
  return <div className="text-xs text-faint-foreground">
    {version.data && <p>{documentOperations(version.data.content.openapi)
      .filter(op => binding.operations.includes(op.key)).map(op => op.label).join(', ')}</p>}
    {version.isError && <ErrorLine error={version.error} />}
    <p>{t('executionNotRecorded')}</p>
  </div>
}
