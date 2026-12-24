// Browser entry for shared agreement identities and exact versions.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link, useParams, useSearch, useNavigate } from '@tanstack/react-router'
import { useRef, useState } from 'react'
import { startAgreement } from '@/api/agreements'
import { agreementKeys, agreementsQuery, agreementQuery, saveAgreementAnswer } from '@/api/agreements'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { AgreementEditor } from './agreement-editor'
import { useMessages } from '@/i18n'
import { agreementsMessages, stateText } from './messages'

export function AgreementsPage() {
  const { projectId } = useParams({ from: '/projects/$projectId/agreements' })
  const { agreement, version } = useSearch({ from: '/projects/$projectId/agreements' })
  return <AgreementsView key={projectId} projectId={projectId} id={agreement} number={version} />
}
function AgreementsView({ projectId, id, number }: { projectId: string; id?: string; number?: number }) {
  const t = useMessages(agreementsMessages)
  const client = useQueryClient(), navigate = useNavigate()
  const list = useQuery(agreementsQuery(projectId))
  const selected = useQuery(agreementQuery(projectId, id, number))
  const [reload, setReload] = useState(0)
  const [reason, setReason] = useState('')
  const [title, setTitle] = useState('Login')
  const command = useRef<{ kind: 'new' | 'continue'; id: string } | null>(null)
  const start = useMutation({ mutationFn: (kind: 'new' | 'continue') => {
    if (command.current && command.current.kind !== kind) throw new Error(t('retryPending'))
    command.current ??= { kind, id: crypto.randomUUID() }
    return kind === 'continue'
      ? startAgreement(projectId, command.current.id, undefined, id, reason)
      : startAgreement(projectId, command.current.id, { capability: title, purpose: '', behavior: '',
        acceptance: [], parties: [], openapi: { openapi: '3.1.0', info: { title, version: '1' }, paths: {} } })
  }, onSuccess: async v => {
    await saveAgreementAnswer(client, projectId, v.agreement_id, undefined, v)
    await client.invalidateQueries({ queryKey: agreementKeys.list(projectId) })
    await navigate({ to: '/projects/$projectId/agreements', params: { projectId }, search: { agreement: v.agreement_id } })
    command.current = null
  } })
  return <main className="flex-1 overflow-y-auto p-6"><div className="mx-auto max-w-5xl space-y-5">
    <h1 data-sidebar-toggle-space className="text-lg font-semibold">{t('pageTitle')}</h1>
    <Link to="/projects/$projectId/workspace" params={{ projectId }}>{t('workspace')}</Link>
    {list.isError && <ErrorLine error={list.error} />}
    {list.isPending && <SkeletonContent label={t('contractsLoading')} />}
    <nav className="flex flex-wrap gap-4" aria-label={t('contracts')}>{list.data?.map(v =>
      <Link key={v.agreement_id} to="/projects/$projectId/agreements" params={{ projectId }}
        search={{ agreement: v.agreement_id }}>{v.content.capability} · v{v.version} · {stateText(t, v.state)}</Link>)}</nav>
    <div className="flex gap-2"><input className="rounded border border-border p-2" dir="auto" aria-label={t('newContractName')}
      value={title} disabled={start.isPending || start.isError} onChange={e => setTitle(e.target.value)} />
      <Button onClick={() => start.mutate('new')} disabled={start.isPending}>{t('newContract')}</Button></div>
    {start.isError && <ErrorLine error={start.error} />}
    {selected.isError && <ErrorLine error={selected.error} />}
    {id !== undefined && selected.isPending && <SkeletonContent label={t('contractLoading')} layout="form" />}
    {selected.data && <>
      <label>{t('version')}<select aria-label={t('contractVersion')} value={selected.data.version} onChange={e => {
        void navigate({ to: '/projects/$projectId/agreements', params: { projectId },
          search: { agreement: id, version: Number(e.target.value) } })
      }}>{Array.from({ length: list.data?.find(v => v.agreement_id === id)?.version ?? selected.data.version }, (_, i) =>
        <option key={i + 1} value={i + 1}>v{i + 1}</option>)}</select></label>
      {selected.data.state === 'Agreed' && <div className="flex gap-2">
        <input className="rounded border border-border p-2" dir="auto" aria-label={t('changeReason')} value={reason}
          disabled={start.isPending || start.isError} onChange={e => setReason(e.target.value)} placeholder={t('changeReasonPlaceholder')} />
        <Button disabled={!reason.trim() || start.isPending} onClick={() => start.mutate('continue')}>{t('startNextDraft')}</Button>
      </div>}
      <AgreementEditor key={`${id}:${selected.data.version}:${reload}`} version={selected.data} projectId={projectId}
        onSaved={v => {
          void saveAgreementAnswer(client, projectId, id, number, v)
          void client.invalidateQueries({ queryKey: agreementKeys.list(projectId) })
        }} onReload={() => { start.reset(); void selected.refetch().then(() => setReload(n => n + 1)) }} />
    </>}
  </div></main>
}
