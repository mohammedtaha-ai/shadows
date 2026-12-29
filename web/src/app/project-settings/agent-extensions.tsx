import { said, tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import { useNavigate } from '@tanstack/react-router'
import { ArrowLeft, ChevronRight, KeyRound } from 'lucide-react'
import { nativeAccessQuery, saveNativeAccess, type AccessEdit, type NativeAccess, type NativeRole } from '@/api/native-access'
import { ApiError } from '@/api/error'
import type { NativeCli } from '@/api/native-extensions'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'

type Props = { projectId: string; cli: NativeCli; role: NativeRole }
type Rule = NativeAccess['rules'][number]
type Change = AccessEdit['changes'][number]

export function AgentExtensions({ projectId, cli, role }: Props) {
  const navigate = useNavigate()
  const origin = {projectId, role, cli, panel:'access' as const}
  const access = useQuery(nativeAccessQuery(projectId, cli))
  const [detail, setDetail] = useState<string>()
  const [retry, setRetry] = useState<AccessEdit>()
  const [busy, setBusy] = useState(false)
  const [message, setMessage] = useState('')
  const lock = useRef(false)
  const data = access.isError ? undefined : access.data
  const rules = data?.rules.filter(r => r.role === role) ?? []
  const saved = data?.saved.filter(s => s.role === role) ?? []
  const plugins = rules.filter(r => r.item.kind === 'plugin')
  const skills = rules.filter(r => r.item.kind === 'skill')
  const standalone = skills.filter(r => !r.item.parent_key)
  const plugin = plugins.find(r => r.item.key === detail)
  const children = (key: string) => skills.filter(r => r.item.parent_key === key)
  const legacy = saved.filter(s => ![...plugins, ...standalone].some(r =>
    r.item.key === s.item_key && r.item.revision === s.item_revision && r.enabled && r.scope === 'agent'))
  const visible = plugin ? [plugin, ...children(plugin.item.key)] : [...plugins, ...standalone]
  const reasons = new Map<string, number>()
  for (const r of visible) if (r.reason) reasons.set(said(r.reason), (reasons.get(said(r.reason)) ?? 0) + 1)
  const shared = [...reasons].filter(([, n]) => n > 1)
  const pending = retry?.expected_profile === data?.profile_id ? retry : undefined
  const disabled = busy || !!pending || access.isFetching

  async function save(body: AccessEdit) {
    if (lock.current) return
    lock.current = true
    setBusy(true)
    setMessage('')
    try {
      const ack = await saveNativeAccess(projectId, cli, body)
      setRetry(undefined)
      const fresh = await access.refetch()
      if (fresh.isError || ack.project_id !== projectId || ack.cli !== cli ||
          ack.profile_id !== body.expected_profile || fresh.data?.profile_id !== ack.profile_id ||
          fresh.data.revision !== ack.revision) setMessage(tr('projectSettings.accessChangedReviewTheLatestSettings'))
      else setMessage(tr('projectSettings.accessSaved'))
    } catch (error) {
      if (error instanceof ApiError && 'status' in error.problem && error.problem.status !== undefined && error.problem.status < 500) {
        setRetry(undefined)
        setMessage(error.message)
        await access.refetch()
      } else {
        setRetry(body)
        setMessage(tr('projectSettings.saveNotConfirmedRetryTheSameRequest'))
      }
    } finally {
      lock.current = false
      setBusy(false)
    }
  }

  function change(delta: Change) {
    if (!data || disabled) return
    void save({command_id: crypto.randomUUID(), expected_profile: data.profile_id,
      expected_revision: data.revision, changes: [delta]})
  }

  function row(r: Rule) {
    const {item, enabled, scope} = r
    const reason = r.reason ? said(r.reason) : null
    const group = item.kind === 'plugin'
    const list = group ? children(item.key) : []
    const blocked = legacy.some(s => s.item_key === item.key || s.item_key === item.parent_key ||
      list.some(c => c.item.key === s.item_key))
    const label = <>
      <span className="block font-medium"><bdi>{item.name}</bdi></span>
      <span className="block text-xs text-muted-foreground">
        {group ? <>{tr('projectSettings.ofSkills', { marketplace: item.marketplace, count: list.filter(c => c.enabled).length, count2: list.length })}</> : item.description || item.marketplace}
      </span>
      {group && plugin && <span className="block text-xs text-muted-foreground">{item.description}</span>}
      {reason && reasons.get(reason) === 1 && <span className="block text-xs text-muted-foreground">{reason}</span>}
      {blocked && <span className="block text-xs text-muted-foreground">{tr('projectSettings.removeTheEarlierGrantFirst')}</span>}
    </>
    return <li key={item.key} className="flex items-center gap-3 py-3 text-sm">
      {group && !plugin ? <button type="button" aria-label={item.name} title={item.key}
        className="flex min-w-0 flex-1 items-center gap-2 rounded-lg p-2 text-lead hover:bg-muted/50 focus-visible:ring-2 focus-visible:ring-ring"
        onClick={() => setDetail(item.key)}>
        <span className="min-w-0 flex-1 break-words">{label}</span>
        <ChevronRight className="size-4 shrink-0" aria-hidden />
      </button> : <div className="min-w-0 flex-1 break-words px-2">{label}</div>}
      <span className="text-xs text-muted-foreground">{scope === 'agent' ? tr('projectSettings.agent') : scope === 'provider' ? tr('projectSettings.provider') : tr('projectSettings.blocked')}</span>
      {scope === 'agent' && !blocked && <input type="checkbox" role="switch" aria-label={item.name}
        className="relative h-5 w-9 shrink-0 cursor-pointer appearance-none rounded-full bg-muted-foreground/50 before:absolute before:start-0.5 before:top-0.5 before:size-4 before:rounded-full before:bg-white checked:bg-primary checked:before:start-[18px] focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-40"
        disabled={disabled || !data?.complete || (!!item.parent_key && !plugin?.enabled)}
        checked={enabled} onChange={() => change({role,item_key:item.key,item_revision:item.revision,enabled:!enabled})} />}
    </li>
  }

  const section = (name:string, entries:Rule[]) => entries.length > 0 &&
    <div><h3 className="text-xs font-semibold text-muted-foreground">{name}</h3>
      <ul className="divide-y divide-border">{entries.map(row)}</ul></div>
  return <section aria-label={tr('projectSettings.agentAccess')} className="space-y-3">
    <div className="flex flex-wrap items-center justify-between gap-2">
      <h2 tabIndex={-1} id="agent-access" className="flex items-center gap-2 text-sm font-medium">
        <KeyRound aria-hidden className="size-4 text-primary" />{tr('projectSettings.agentAccess')}
      </h2>
      <Button size="sm" variant="outline" onClick={() => void navigate({
        to:'/extensions', search: prev => ({settings:prev.settings,agent:prev.agent,
          origin,cli,tab:'marketplace',project:projectId,agent_role:role}),
      })}>{tr('projectSettings.browseMarketplace')}</Button>
    </div>
    {access.isPending && <p role="status" className="text-xs">{tr('projectSettings.loadingAccess')}</p>}
    {access.error && <><ErrorLine error={access.error} /><Button size="sm" variant="outline" onClick={() => void access.refetch()}>{tr('projectSettings.retryAccess')}</Button></>}
    {data && <>
      {data.reason && <p role="status" className="text-xs text-muted-foreground">{said(data.reason)}</p>}
      {message && <p role="status" className="text-xs">{message}</p>}
      {pending && <Button size="sm" disabled={busy}
        onClick={() => void save(pending)}>{tr('projectSettings.retrySave')}</Button>}
      {!visible.length && !legacy.length && <p className="text-xs text-muted-foreground">{tr('projectSettings.noExtensionsListedForThisAgent')}</p>}
      {plugin && <Button variant="outline" size="sm" onClick={() => setDetail(undefined)}>
        <ArrowLeft aria-hidden />{tr('projectSettings.backToAccess')}</Button>}
      {shared.map(([reason,n]) => <p key={reason} className="border-s-2 border-border ps-3 text-xs text-muted-foreground">
        {reason} <span>{tr('projectSettings.items', { n })}</span>
      </p>)}
      {section(tr('projectSettings.plugins'), plugin ? [plugin] : plugins)}
      {section(tr('projectSettings.skills'), plugin ? children(plugin.item.key) : standalone)}
      {!plugin && legacy.map(s => <div key={s.item_key} className="flex items-center gap-3 text-xs">
        {rules.some(r => r.item.key === s.item_key)
          ? <span className="min-w-0 flex-1 break-all">{tr('projectSettings.earlierGrant', { name: rules.find(r => r.item.key === s.item_key)?.item.name, revision: s.item_revision.slice(0,12) })}</span>
          : <button type="button" className="min-w-0 flex-1 break-all text-lead hover:underline" title={s.item_key}
              onClick={() => void navigate({to:'/extensions',search:previous => ({
                settings:previous.settings,agent:previous.agent,origin,cli,item:s.item_key,
                project:projectId,profile:data.profile_id,agent_role:role,
              })})}>{tr('projectSettings.unavailable', { item_key: s.item_key.slice(0,12) })}</button>}
        <Button size="sm" variant="outline" disabled={disabled}
          onClick={() => change({role,item_key:s.item_key,item_revision:s.item_revision,enabled:false})}>{tr('projectSettings.remove')}</Button>
      </div>)}
      <p className="text-xs text-muted-foreground">{tr('projectSettings.changesApplyWhenThisAgentNextOpens')}</p>
    </>}
  </section>
}
