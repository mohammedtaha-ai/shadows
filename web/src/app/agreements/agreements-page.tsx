// Browser entry for shared agreement identities and exact versions.
import { tr, word } from '@/i18n'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link, useParams, useSearch, useNavigate } from '@tanstack/react-router'
import { useRef, useState } from 'react'
import { startAgreement } from '@/api/agreements'
import { agreementKeys, agreementsQuery, agreementQuery, saveAgreementAnswer } from '@/api/agreements'
import { cn } from 'cn'
import { Plus, ScrollText } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { fieldClass } from '@/components/ui/input'
import { Nothing, rowClass } from '../home/section'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ProjectPageFrame } from '@/app/project/page-frame'
import { ErrorLine } from '../error-line'
import { AgreementEditor } from './agreement-editor'

export function AgreementsPage() {
  const { projectId } = useParams({ from: '/projects/$projectId/agreements' })
  const { agreement, version } = useSearch({ from: '/projects/$projectId/agreements' })
  return <AgreementsView key={projectId} projectId={projectId} id={agreement} number={version} />
}
function AgreementsView({ projectId, id, number }: { projectId: string; id?: string; number?: number }) {
  const client = useQueryClient(), navigate = useNavigate()
  const list = useQuery(agreementsQuery(projectId))
  const selected = useQuery(agreementQuery(projectId, id, number))
  const [reload, setReload] = useState(0)
  const [reason, setReason] = useState('')
  const [title, setTitle] = useState('Login')
  const command = useRef<{ kind: 'new' | 'continue'; id: string } | null>(null)
  const start = useMutation({ mutationFn: (kind: 'new' | 'continue') => {
    if (command.current && command.current.kind !== kind) throw new Error(tr('agreements.retryPending'))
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
  return <ProjectPageFrame projectId={projectId} page="contracts">
    {list.isError && <ErrorLine error={list.error} />}
    {list.isPending && <SkeletonContent label={tr('agreements.loadingContracts')} />}
    <div className="flex flex-wrap items-center gap-2"><input className={cn(fieldClass, 'w-60 max-sm:w-full')} aria-label={tr('agreements.newContractName')}
      value={title} disabled={start.isPending || start.isError} onChange={e => setTitle(e.target.value)} />
      <Button size="lg" variant={id === undefined ? 'default' : 'outline'} onClick={() => start.mutate('new')} disabled={start.isPending}><Plus aria-hidden />{tr('agreements.newContract')}</Button></div>
    {list.data?.length === 0 && <Nothing>{tr('agreements.noContractYetNameTheFirstOne')}</Nothing>}
    {(list.data?.length ?? 0) > 0 && <nav className="divide-y divide-border/70 overflow-hidden rounded-xl border border-border bg-card" aria-label={tr('agreements.contracts')}>{list.data?.map(v =>
      <Link key={v.agreement_id} to="/projects/$projectId/agreements" params={{ projectId }}
        search={{ agreement: v.agreement_id }} aria-current={v.agreement_id === id ? 'page' : undefined}
        className={cn(rowClass, 'aria-[current=page]:bg-muted')}>
        <ScrollText aria-hidden className="size-4 shrink-0 text-muted-foreground" />
        <span dir="auto" className="min-w-0 flex-1 truncate text-sm font-medium">{v.content.capability}</span>
        <span className={cn('shrink-0 rounded-full px-2 py-0.5 text-2xs font-semibold', v.state === 'Agreed' ? 'bg-success/15 text-success' : 'bg-warning/15 text-warning')}>v{v.version} · {word(v.state)}</span>
      </Link>)}</nav>}
    {start.isError && <ErrorLine error={start.error} />}
    {selected.isError && <ErrorLine error={selected.error} />}
    {id !== undefined && selected.isPending && <SkeletonContent label={tr('agreements.loadingContract')} layout="form" />}
    {selected.data && <>
      <label className="flex items-center gap-2 text-sm text-muted-foreground">{tr('agreements.version')} <select className={cn(fieldClass, 'w-auto')} aria-label={tr('agreements.contractVersion')} value={selected.data.version} onChange={e => {
        void navigate({ to: '/projects/$projectId/agreements', params: { projectId },
          search: { agreement: id, version: Number(e.target.value) } })
      }}>{Array.from({ length: list.data?.find(v => v.agreement_id === id)?.version ?? selected.data.version }, (_, i) =>
        <option key={i + 1} value={i + 1}>v{i + 1}</option>)}</select></label>
      {selected.data.state === 'Agreed' && <div className="flex gap-2">
        <input className={cn(fieldClass, 'min-w-0 flex-1')} aria-label={tr('agreements.changeReason')} value={reason}
          disabled={start.isPending || start.isError} onChange={e => setReason(e.target.value)} placeholder={tr('agreements.whyChangeThisAgreement')} />
        <Button disabled={!reason.trim() || start.isPending} onClick={() => start.mutate('continue')}>{tr('agreements.startNextDraft')}</Button>
      </div>}
      <AgreementEditor key={`${id}:${selected.data.version}:${reload}`} version={selected.data} projectId={projectId}
        onSaved={v => {
          void saveAgreementAnswer(client, projectId, id, number, v)
          void client.invalidateQueries({ queryKey: agreementKeys.list(projectId) })
        }} onReload={() => { start.reset(); void selected.refetch().then(() => setReload(n => n + 1)) }} />
    </>}
  </ProjectPageFrame>
}
