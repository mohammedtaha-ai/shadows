import { useQuery } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { ChevronRight, KeyRound } from 'lucide-react'
import { nativeAccessQuery, type NativeRole } from '@/api/native-access'
import type { NativeCli } from '@/api/native-extensions'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'

type Props = { projectId: string; cli: NativeCli; role: NativeRole }

export function AgentExtensions({ projectId, cli, role }: Props) {
  const navigate = useNavigate()
  const origin = {projectId, role, cli, panel:'access' as const}
  const access = useQuery(nativeAccessQuery(projectId, cli))
  const data = access.isError ? undefined : access.data
  const rules = data?.rules.filter(r => r.role === role) ?? []
  const saved = data?.saved.filter(s => s.role === role) ?? []
  const keys = new Set([...saved.map(s => s.item_key), ...rules.map(r => r.item.key)])
  return <section aria-label="Agent access" className="space-y-3">
    <div className="flex flex-wrap items-center justify-between gap-2">
      <h2 tabIndex={-1} id="agent-access" className="flex items-center gap-2 text-sm font-medium">
        <KeyRound aria-hidden className="size-4 text-primary" />Agent access
      </h2>
      <Button size="sm" variant="outline" onClick={() => void navigate({
        to:'/extensions', search: prev => ({settings:prev.settings,agent:prev.agent,
          origin,cli,tab:'marketplace',project:projectId,agent_role:role}),
      })}>Browse marketplace</Button>
    </div>
    {access.isPending && <p role="status" className="text-xs">Loading access…</p>}
    {access.error && <><ErrorLine error={access.error} /><Button size="sm" variant="outline" onClick={() => void access.refetch()}>Retry access</Button></>}
    {data && <>
      {data.reason && <p role="status" className="text-xs text-muted-foreground">{data.reason}</p>}
      {!keys.size && <p className="text-xs text-muted-foreground">No extensions listed for this agent.</p>}
      <ul className="divide-y divide-border">
        {[...keys].map(key => {
          const rule = rules.find(r => r.item.key === key)
          const approval = saved.find(s => s.item_key === key)
          const stale = !rule || (approval && approval.item_revision !== rule.item.revision)
          const name = stale ? 'Unavailable · ' + key.slice(0, 12) : rule.item.name
          return <li key={key}>
            <button type="button" aria-label={name} title={key}
              className="flex w-full items-center gap-3 rounded-lg px-2 py-3 text-left hover:bg-muted/50 focus-visible:ring-2 focus-visible:ring-ring"
              onClick={() => void navigate({ to: '/extensions', search: previous => ({
                settings:previous.settings,agent:previous.agent,origin,cli,item:key,
                project:projectId,profile:data.profile_id,agent_role:role,
              }) })}>
              <span className="min-w-0 flex-1 text-sm break-words"><bdi>{name}</bdi>
                <span className="block text-xs text-muted-foreground">{stale ? 'Saved revision ' + approval?.item_revision : rule.reason ?? rule.item.marketplace}</span>
              </span>
              <span className="text-xs text-muted-foreground">{approval ? 'Saved' : rule?.scope === 'agent' ? 'Off' : rule?.scope}</span>
              <ChevronRight className="size-4 shrink-0" aria-hidden />
            </button>
          </li>
        })}
      </ul>
    </>}
  </section>
}
