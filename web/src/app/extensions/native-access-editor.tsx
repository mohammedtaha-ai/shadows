import { useQuery } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import { nativeAccessQuery, saveNativeAccess, type AccessEdit, type NativeRole } from '@/api/native-access'
import type { NativeCli, NativeDetail } from '@/api/native-extensions'
import { ApiError } from '@/api/error'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'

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
const labels = { planner: 'Planner', ui_ux: 'UI/UX Designer' }
type Change = AccessEdit['changes'][number]

export function NativeAccessEditor({ projectId, projectName, cli, item, profileId, role, detail, cancel, onSaved }: Props) {
  const query = useQuery(nativeAccessQuery(projectId, cli))
  const [edits, setEdits] = useState<Change[]>([])
  const [base, setBase] = useState<number>()
  const [retry, setRetry] = useState<AccessEdit>()
  const [busy, setBusy] = useState(false)
  const [conflict, setConflict] = useState(false)
  const [message, setMessage] = useState('')
  const attempt = useRef<Attempt | null>(null)
  const lock = useRef(false)
  const data = query.data
  if (query.error || data?.profile_id !== profileId || (detail && detail.profile_id !== profileId)) {
    if (query.isPending) return <p role="status">Loading access…</p>
    return <div className="space-y-2 text-xs">
      {query.error ? <ErrorLine error={query.error} /> : <p role="alert">Extension profile changed. Reopen the project to review access.</p>}
      <Button size="sm" onClick={() => void query.refetch()}>Retry access</Button>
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
      if (result.isError || !fresh || fresh.profile_id !== profileId || fresh.revision < ack.revision ||
          body.changes.some(c => fresh.saved.some(s => s.role === c.role && s.item_key === item &&
            (!c.enabled || c.item_revision === s.item_revision)) !== c.enabled)) {
        setMessage('Access changed. Check the latest settings.')
        return
      }
      setMessage('Access saved')
      onSaved?.()
    } catch (error) {
      if (error instanceof ApiError && error.problem.kind !== 'unreachable' && error.problem.status < 500) {
        setConflict(true)
        setRetry(undefined)
        setMessage(error.message)
        await query.refetch()
      } else {
        setRetry(body)
        setMessage('Save not confirmed. Retry the same request.')
      }
    } finally { lock.current = false; setBusy(false) }
  }
  return <section aria-label="Agent access" className="surface-panel space-y-3 rounded-xl p-4 text-sm">
    <h3 className="font-medium">Agent access · <bdi>{projectName}</bdi> · {provider}</h3>
    <p className="text-xs text-muted-foreground">Changes apply at the next opening. Running sessions and earlier messages stay unchanged.</p>
    {data.reason && <p className="text-xs">{data.reason}</p>}
    {stale.map(s => <div key={s.role} className="space-y-2 break-all">
      <p>{labels[s.role]} · Saved revision {s.item_revision}</p>
      <Button size="sm" variant="outline" disabled={busy || changed || !!retry} onClick={() => void submit([{...s, enabled:false}])}>
        {role ? 'Revoke access' : 'Revoke access for ' + labels[s.role]}
      </Button>
    </div>)}
    {!stale.length && rules.map(r => {
      const original = saved.some(s => s.role === r.role)
      const checked = edits.find(e => e.role === r.role)?.enabled ?? original
      const writable = current && data.complete && r.scope === 'agent' && r.item.revision === detail?.item.revision
      return <div key={r.role} className="space-y-1">
        {writable ? <label className="flex items-center gap-2">
          <input type="checkbox" className="accent-primary" checked={checked} disabled={busy || changed || !!retry}
            onChange={() => {
              const next = edits.filter(e => e.role !== r.role)
              if (!checked !== original) next.push({role:r.role, item_key:item, item_revision:r.item.revision, enabled:!checked})
              setBase(next.length ? data.revision : undefined)
              setEdits(next)
              setMessage('')
            }} />{labels[r.role]}
        </label> : <p>{labels[r.role]} · {r.scope === 'provider' ? 'Managed by ' + provider : r.scope === 'built_in' ? 'Built-in' : 'Unavailable'}</p>}
        <p className="text-xs text-muted-foreground">{r.reason} Effective access · {r.effective} · {r.applies.replaceAll('_',' ')}</p>
      </div>
    })}
    {!rules.length && !saved.length && <p>No access available for this item.</p>}
    {message && <p role="status">{message}</p>}
    {changed && <Button size="sm" variant="outline" disabled={busy} onClick={reset}>Review changes</Button>}
    <div className="flex flex-wrap gap-2">
      {retry ? <Button size="sm" disabled={busy || changed} onClick={() => void submit(retry.changes)}>Retry save</Button>
        : !stale.length && current && rules.some(r=>r.scope === 'agent') &&
          <Button size="sm" disabled={busy || changed || !data.complete || !edits.length || edits.length > 100} onClick={() => void submit(edits)}>Save access</Button>}
      <Button size="sm" variant="outline" disabled={busy} onClick={() => { reset(); cancel() }}>Cancel</Button>
    </div>
  </section>
}
