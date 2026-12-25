import { useQuery } from '@tanstack/react-query'
import { Flower, Layers } from 'lucide-react'
import { type CSSProperties, type ReactNode, useRef, useState } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import { nativeAccessQuery, saveNativeAccess, type AccessEdit, type NativeRole } from '@/api/native-access'
import type { NativeCli, NativeDetail } from '@/api/native-extensions'
import { ApiError } from '@/api/error'
import { Button } from '@/components/ui/button'
import { useCoreWords } from '../core-words'
import { ErrorLine } from '../error-line'
import { Ltr, useMessages } from '@/i18n'
import { extensionMessages } from './messages'

type Props = {
  projectId: string
  projectName: string
  cli: NativeCli
  item: string
  profileId: string
  role?: NativeRole
  detail?: NativeDetail
  cancel: () => void
  onSaved?: () => void
}
const EFFECT = { included: 'effectIncluded', excluded: 'effectExcluded', unknown: 'effectUnknown' } as const
/** When a change of this access is felt. */
const TIMING = { next_open: 'timingNextOpen', new_session: 'timingNewSession', provider: 'timingProvider' } as const
const labelKeys = { planner: 'rolePlanner', ui_ux: 'roleDesigner' } as const
/** The roles' own marks: Planner layers in violet, designer petals in rose. */
const marks = { planner: { Icon: Layers, tone: 'var(--accent-line)' }, ui_ux: { Icon: Flower, tone: 'var(--destructive-foreground)' } }
function RoleMark({ role }: { role: NativeRole }) {
  const { Icon, tone } = marks[role]
  return <span aria-hidden style={{ '--tone': tone } as CSSProperties}
    className="flex size-[34px] shrink-0 items-center justify-center rounded-xl bg-[color-mix(in_srgb,var(--tone)_12%,var(--card))] text-(--tone) shadow-[inset_0_0_0_1px_color-mix(in_srgb,var(--tone)_21%,transparent)]">
    <Icon className="size-[18px]" strokeWidth={1.85} />
  </span>
}
type Change = AccessEdit['changes'][number]

export function NativeAccessEditor({ projectId, projectName, cli, item, profileId, role, detail, cancel, onSaved }: Props) {
  const t = useMessages(extensionMessages)
  const core = useCoreWords()
  const labels = { planner: t(labelKeys.planner), ui_ux: t(labelKeys.ui_ux) }
  const query = useQuery(nativeAccessQuery(projectId, cli))
  const [edits, setEdits] = useState<Change[]>([])
  const [base, setBase] = useState<number>()
  const [retry, setRetry] = useState<AccessEdit>()
  const [busy, setBusy] = useState(false)
  const [conflict, setConflict] = useState(false)
  const [message, setMessage] = useState<ReactNode>('')
  const attempt = useRef<Attempt | null>(null)
  const lock = useRef(false)
  const data = query.data
  if (query.error || data?.profile_id !== profileId || (detail && detail.profile_id !== profileId)) {
    if (query.isPending) return <p role="status">{t('loadingAccess')}</p>
    return <div className="space-y-2 text-xs">
      {query.error ? <ErrorLine error={query.error} /> : <p role="alert">{t('profileChanged')}</p>}
      <Button size="sm" onClick={() => void query.refetch()}>{t('retryAccess')}</Button>
    </div>
  }
  const matches = (r: {role: NativeRole}) => !role || role === r.role
  const rules = data.rules.filter(r => r.item.key === item && matches(r))
  const saved = data.saved.filter(s => s.item_key === item && matches(s))
  const current = detail?.item.key === item && detail.item.installed
  const stale = saved.filter(s => !current || !data.complete || !rules.some(r =>
    r.role === s.role && r.scope === 'agent' && r.item.revision === s.item_revision &&
    detail?.item.revision === s.item_revision))
  const changed = conflict || (base !== undefined && base !== data.revision) ||
    edits.some(e => !rules.some(r => r.role === e.role && r.item.revision === e.item_revision && r.scope === 'agent'))
  const provider = cli === 'codex' ? 'Codex' : 'Claude Code'
  function reset() {
    setEdits([]); setBase(undefined); setRetry(undefined); setConflict(false); setMessage('')
    attempt.current = null
  }
  async function submit(changes: Change[]) {
    if (!data || lock.current || changed || !changes.length) return
    const input = { expected_profile: profileId, expected_revision: data.revision,
      changes: [...changes].sort((a,b) => a.role.localeCompare(b.role)) }
    attempt.current = attemptFor(attempt.current, input)
    const body = retry ?? { ...input, command_id: attempt.current.commandId }
    lock.current = true
    setBusy(true)
    setMessage('')
    try {
      const ack = await saveNativeAccess(projectId, cli, body)
      if (ack.project_id !== projectId || ack.cli !== cli || ack.profile_id !== profileId) throw new Error('Unexpected access target')
      const result = await query.refetch()
      const fresh = result.data
      reset()
      const effective = (c: Change) => fresh?.saved.some(s =>
        s.role === c.role && s.item_key === item && (!c.enabled || c.item_revision === s.item_revision)
      ) || fresh?.rules.some(r => r.role === c.role && r.item.key === item && r.enabled)
      if (result.isError || !fresh || fresh.profile_id !== profileId || fresh.revision < ack.revision ||
          body.changes.some(c => effective(c) !== c.enabled)) {
        setMessage(t('accessChanged'))
        return
      }
      setMessage(t('accessSaved'))
      onSaved?.()
    } catch (error) {
      if (error instanceof ApiError && 'status' in error.problem && error.problem.status !== undefined && error.problem.status < 500) {
        setConflict(true)
        setRetry(undefined)
        setMessage(<Ltr>{error.message}</Ltr>)
        await query.refetch()
      } else {
        setRetry(body)
        setMessage(t('saveNotConfirmed'))
      }
    } finally { lock.current = false; setBusy(false) }
  }
  return <section aria-label={t('agentAccess')} className="space-y-2 pt-2 text-sm">
    <div className="flex flex-wrap items-center justify-between gap-3">
      <h3 className="text-base font-semibold tracking-[-0.15px]">{t('agentAccess')}</h3>
      <span className="rounded-[7px] border border-border bg-card px-2 py-[3px] text-[11px] text-muted-foreground"><bdi>{projectName}</bdi> · {provider}</span>
    </div>
    <p className="text-xs text-muted-foreground">{t('accessChangesApply', { provider })}</p>
    {data.reason && <p className="text-xs">{core.why(data.reason)}</p>}
    {stale.map(s => <div key={s.role} className="flex flex-wrap items-center gap-3 border-b border-border py-3.5 break-all">
      <RoleMark role={s.role} />
      <p className="min-w-0 flex-1 text-[13px] font-semibold">{labels[s.role]} · {t('savedRevision')} <Ltr>{s.item_revision}</Ltr></p>
      <Button size="sm" variant="outline" disabled={busy || changed || !!retry} onClick={() => void submit([{item_key:s.item_key,item_revision:s.item_revision,role:s.role, enabled:false}])}>
        {role ? t('revokeAccess') : t('revokeAccessFor', { role: labels[s.role] })}
      </Button>
    </div>)}
    {!stale.length && rules.map(r => {
      const original = r.enabled || saved.some(s => s.role === r.role)
      const checked = edits.find(e => e.role === r.role)?.enabled ?? original
      const writable = current && data.complete && r.scope === 'agent' && r.item.revision === detail?.item.revision
      return <div key={r.role} className="flex items-center gap-3 border-b border-border py-3.5">
        <RoleMark role={r.role} />
        <div className="min-w-0 flex-1 space-y-0.5">
        {writable ? <label className="flex min-h-8 cursor-pointer items-center justify-between gap-3 text-[13px] font-semibold">
          <span>{labels[r.role]}</span>
          <input type="checkbox" role="switch" checked={checked} disabled={busy || changed || !!retry}
            className="relative h-[21px] w-[35px] shrink-0 cursor-pointer appearance-none rounded-full bg-muted-foreground/70 outline-none transition-colors before:absolute before:top-[3px] before:start-[3px] before:size-[15px] before:rounded-full before:bg-white before:transition-[inset-inline-start] checked:bg-primary checked:before:start-[17px] checked:before:bg-primary-foreground focus-visible:ring-3 focus-visible:ring-ring/50 disabled:opacity-50 motion-reduce:transition-none motion-reduce:before:transition-none"
            onChange={() => {
              const next = edits.filter(e => e.role !== r.role)
              if (!checked !== original) next.push({role:r.role, item_key:item, item_revision:r.item.revision, enabled:!checked})
              setBase(next.length ? data.revision : undefined)
              setEdits(next)
              setMessage('')
            }} />
        </label> : <p className="text-[13px] font-semibold">{labels[r.role]} · {r.scope === 'provider' ? t('managedBy', { provider }) : r.scope === 'built_in' ? t('builtIn') : t('unavailable')}</p>}
        <p className="text-xs text-muted-foreground">{r.reason != null && `${core.why(r.reason)} `}{t('effectiveAccess')} · {t(EFFECT[r.effective])} · {t(TIMING[r.applies])}</p>
        </div>
      </div>
    })}
    {!rules.length && !saved.length && <p>{t('noAccess')}</p>}
    {message && <p role="status">{message}</p>}
    {changed && <Button size="sm" variant="outline" disabled={busy} onClick={reset}>{t('reviewChanges')}</Button>}
    <div className="flex flex-wrap justify-end gap-2 pt-2">
      <Button variant="outline" disabled={busy} onClick={() => { reset(); cancel() }}>{t('cancel')}</Button>
      {retry ? <Button className="font-semibold" disabled={busy || changed} onClick={() => void submit(retry.changes)}>{t('retrySave')}</Button>
        : !stale.length && current && rules.some(r=>r.scope === 'agent') &&
          <Button className="font-semibold" disabled={busy || changed || !data.complete || !edits.length || edits.length > 100} onClick={() => void submit(edits)}>{t('saveAccess')}</Button>}
    </div>
  </section>
}
