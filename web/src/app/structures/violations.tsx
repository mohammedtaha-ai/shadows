// One job: what the project's code already breaks, file by file, and the person's exceptions to it.
import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'
import { allowException, exceptionsQuery, structureKeys, violationsQuery, withdrawException, type Violation } from '@/api/structures'
import { Button } from '@/components/ui/button'
import { fieldClass } from '@/components/ui/input'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { Nothing, Rows, Section } from '../home/section'
import { ExceptionRequest } from './exception-request'
import { layerName } from './layout'
import { useCommand } from './use-command'

export function Violations({ projectId, checkedAt }: { projectId: string; checkedAt: string | null }) {
  const query = useQuery(violationsQuery(projectId))
  const files = new Map<string, Violation[]>()
  for (const item of query.data ?? []) files.set(item.path, [...files.get(item.path) ?? [], item])
  return <Section title="What breaks it now" count={query.data?.length}
    aside={checkedAt && <span className="text-muted-foreground">Checked {new Date(checkedAt).toLocaleString()}</span>}>
    <p className="text-xs text-muted-foreground">Code that was already there. It is listed for you and blocks no task.</p>
    {query.isPending && <SkeletonContent label="Reading what breaks the structure…" />}
    {query.error && <ErrorLine error={query.error} />}
    {query.data?.length === 0 && <Nothing>{checkedAt ? 'Nothing breaks the structure.' : 'Not checked yet.'}</Nothing>}
    {[...files].map(([path, items]) => <div key={path} className="overflow-hidden rounded-xl border border-border bg-card">
      <p className="break-all border-b border-border/70 bg-muted/40 px-4 py-2 font-mono text-xs"><bdi dir="auto">{path}</bdi></p>
      <ul className="divide-y divide-border/70">{items.map(item => <ViolationRow key={`${item.line}:${item.imports}`} projectId={projectId} item={item} />)}</ul>
    </div>)}
  </Section>
}

function ViolationRow({ projectId, item }: { projectId: string; item: Violation }) {
  const [asking, setAsking] = useState(false)
  const [reason, setReason] = useState('')
  const to = `${item.to.part}.${item.to.layer}`
  const allow = useCommand((command_id, value: { reason: string }) => allowException(projectId, { command_id, path: item.path, to_layer: to, ...value }),
    structureKeys.project(projectId), () => setAsking(false))
  return <li className="space-y-2 px-4 py-3 text-sm">
    <div className="flex flex-wrap items-start gap-x-3 gap-y-1">
      <span className="pt-0.5 font-mono text-2xs text-faint-foreground">line {item.line}</span>
      <div className="min-w-0 flex-1 basis-52 space-y-0.5">
        <p><bdi className="font-semibold">{layerName(`${item.from.part}.${item.from.layer}`)}</bdi> uses <bdi className="font-semibold text-warning">{layerName(to)}</bdi></p>
        <p className="break-all font-mono text-[11px] text-muted-foreground"><bdi dir="ltr">{item.imports}</bdi></p>
        <p className="text-xs text-muted-foreground">Allowed: <bdi>{item.allowed.map(layerName).join(', ') || 'no other layer'}</bdi></p>
      </div>
      {item.exception != null ? <span className="text-xs text-success">Allowed by an exception</span>
        : !asking && <Button size="sm" variant="outline" onClick={() => setAsking(true)}>Allow this</Button>}
    </div>
    {asking && <form className="flex flex-wrap gap-2" onSubmit={event => { event.preventDefault(); if (reason.trim()) allow.mutate({ reason: reason.trim() }) }}>
      <input autoFocus dir="auto" aria-label="Why allow it" placeholder="Why is this all right?" className={`${fieldClass} min-w-48 flex-1`}
        value={reason} onChange={event => setReason(event.target.value)} />
      <Button size="sm" type="submit" disabled={allow.isPending || reason.trim() === ''}>Allow</Button>
      <Button size="sm" type="button" variant="outline" onClick={() => setAsking(false)}>Cancel</Button>
    </form>}
    {allow.error && <ErrorLine error={allow.error} />}
  </li>
}

export function Exceptions({ projectId }: { projectId: string }) {
  const query = useQuery(exceptionsQuery(projectId))
  const withdraw = useCommand((_, value: { id: string }) => withdrawException(projectId, value.id), structureKeys.project(projectId))
  const asked = query.data?.filter(item => item.state === 'asked') ?? []
  const granted = query.data?.filter(item => item.state === 'granted') ?? []
  return <Section title="Exceptions" count={granted.length + asked.length}>
    {query.error && <ErrorLine error={query.error} />}
    {withdraw.error && <ErrorLine error={withdraw.error} />}
    {query.data?.length === 0 && <Nothing>No exceptions. Only you can grant one.</Nothing>}
    {asked.length > 0 && <Rows>{asked.map(item => <ExceptionRequest key={item.id} projectId={projectId} exception={item} />)}</Rows>}
    {granted.length > 0 && <Rows>{granted.map(item => <li key={item.id} className="flex flex-wrap items-start gap-3 px-4 py-3 text-sm">
      <div className="min-w-0 flex-1 basis-52 space-y-0.5">
        <p><bdi dir="auto" className="break-all font-mono text-xs">{item.path}</bdi> may use <bdi className="font-semibold">{layerName(item.to_layer)}</bdi></p>
        <p dir="auto" className="text-xs text-muted-foreground">{item.reason}</p>
      </div>
      <Button size="sm" variant="outline" disabled={withdraw.isPending} onClick={() => withdraw.mutate({ id: item.id })}>Withdraw</Button>
    </li>)}</Rows>}
  </Section>
}
