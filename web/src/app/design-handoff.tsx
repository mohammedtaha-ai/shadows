import { plainModel } from '@/api/model-groups'
import { taskLabel } from '@/api/task-label'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useRef, useState } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import { ApiError } from '@/api/error'
import { harnessCatalogQuery, harnessesQuery } from '@/api/harnesses'
import { handoffDesign, type DesignHandoff, type HandoffAsk, type MockupRevision } from '@/api/mockups'
import { projectsQuery } from '@/api/projects'
import { sessionQuery } from '@/api/sessions'
import {
  invalidateEntries, invalidateOperations, invalidateQueue, invalidateThreadLists,
  queueMessage, threadQuery, threadsQuery, type ThreadEntry,
} from '@/api/threads'
import { Button } from '@/components/ui/button'
import { tabId } from '@/stream'
import { ErrorLine } from './error-line'
import { RoleIcon } from './role-icon'

function useQuestion() {
  const cache = useQueryClient()
  return useMutation({
    mutationFn: ({ thread, ask }: { thread: string; ask: HandoffAsk }) =>
      queueMessage(thread, ask.command_id, ask.prompt, { model: ask.model, mode: ask.mode, effort: ask.effort }, { clientTab: tabId() }),
    onSettled: (_, __, { thread }) => {
      invalidateEntries(cache, thread)
      invalidateOperations(cache, thread)
      invalidateQueue(cache, thread)
      invalidateThreadLists(cache)
    },
  })
}

function QuestionReceipt({ thread, ask, send }: { thread: string; ask: HandoffAsk; send: ReturnType<typeof useQuestion> }) {
  if (send.isPending) return <span role="status">Sending question…</span>
  if (send.data) return <strong role="status">{send.data.status === 'started' ? 'Question started' : 'Question queued'}</strong>
  const contextStart = ask.prompt.lastIndexOf('\n\n[Shadows] Approved design reference:')
  return <div className="space-y-1">
    <p>Message delivery unconfirmed · {plainModel(ask.model)} · {ask.mode} · {ask.effort ?? 'Default effort'}</p>
    <p dir="auto" className="whitespace-pre-wrap">{contextStart < 0 ? ask.prompt : ask.prompt.slice(0, contextStart)}</p>
    {send.error && <ErrorLine error={send.error} />}
    <Button size="sm" variant="outline" onClick={() => send.mutate({ thread, ask })}>Retry message</Button>
  </div>
}

const field = 'min-w-0 max-w-full rounded-lg border border-input bg-input-background p-2 text-xs'
export function SendDesign({ projectId, revision }: { projectId: string; revision: MockupRevision }) {
  const [open, setOpen] = useState(false)
  const attempt = useRef<Attempt | null>(null)
  const commandIdFor = (input: unknown) => {
    attempt.current = attemptFor(attempt.current, input)
    return attempt.current.commandId
  }
  return open ? <HandoffForm projectId={projectId} revision={revision} commandIdFor={commandIdFor}
    clearAttempt={() => { attempt.current = null }} close={() => setOpen(false)} /> :
    <Button size="lg" variant="outline" onClick={() => setOpen(true)}>Send to Planner</Button>
}

function HandoffForm({ projectId, revision, commandIdFor, clearAttempt, close }: {
  projectId: string; revision: MockupRevision; commandIdFor: (input: unknown) => string; clearAttempt: () => void; close: () => void
}) {
  const cache = useQueryClient()
  const [pick, choose] = useState<string>()
  const [note, setNote] = useState('')
  const [ask, setAsk] = useState(false)
  const [text, setText] = useState('')
  const [model, setModel] = useState('')
  const [mode, setMode] = useState('')
  const [effort, setEffort] = useState('')
  const [reviewed, setReviewed] = useState<string>()
  const listing = useQuery(threadsQuery(projectId))
  const harnesses = useQuery(harnessesQuery)
  const project = useQuery(projectsQuery).data?.find(p => p.id === projectId)
  const supportsHandoff = (kind: string) => kind === 'codex' || kind === 'claude-code'
  const planners = listing.data?.filter(t => t.agent_role === 'planner' && t.project_id === projectId &&
    !t.removed_at && supportsHandoff(t.harness)) ?? []
  const clis = harnesses.data?.filter(h => h.available && supportsHandoff(h.kind)) ?? []
  // The list reorders as replies arrive. Pin the first visible destination once.
  if (pick === undefined && listing.isSuccess) choose(planners[0]?.id ?? '')
  const selected = pick ?? ''
  const planner = planners.find(t => t.id === selected)
  const cli = clis.find(h => planner ? h.kind === planner.harness : 'new:' + h.kind === selected)
  const session = useQuery({ ...sessionQuery(planner?.id ?? ''), enabled: ask && !!planner && !!cli })
  const catalog = useQuery({ ...harnessCatalogQuery(cli?.kind ?? ''), enabled: ask && !!cli })
  const choices = session.data
  const current = choices?.current
  const catalogModels = catalog.data?.models ?? []
  const models = planner
    ? choices?.models.filter(m => m.enabled && (m.id === current?.model || catalogModels.some(c => c.id === m.id))) ?? []
    : catalogModels
  const active = models.find(m => m.id === (model || current?.model || models[0]?.id))
  const modes = cli && project ? (choices?.modes ?? cli.modes)
    .filter(m => (!('enabled' in m) || m.enabled) && project.allowed_modes[cli.kind]?.includes(m.id)) : []
  const currentMode = modes.find(m => m.id === (mode || current?.mode || modes[0]?.id))
  const offeredEfforts = active && active.id === current?.model ? choices?.efforts
    : catalogModels.find(m => m.id === active?.id)?.efforts
  const efforts = offeredEfforts?.filter(e => e.enabled) ?? []
  const defaultEffort = active?.id === current?.model ? current?.effort : undefined
  const currentEffort = efforts.find(e => e.id === (effort || defaultEffort || efforts[0]?.id))
  const destination: DesignHandoff['destination'] | undefined = planner ? { kind: 'existing', thread_id: planner.id }
    : cli ? { kind: 'new', harness: cli.kind } : undefined
  const question = ask && cli && active && currentMode && text.trim() && !text.trim().startsWith('/') &&
    (!offeredEfforts?.length || currentEffort) ? {
      text: text.trim(), model: active.id, mode: currentMode.id, effort: currentEffort?.id ?? null,
    } : undefined
  const input = destination && { destination, action: ask ? 'ask' as const : 'reference' as const,
    question, note: note.trim() || null }
  const snapshot = JSON.stringify(input)
  const confirmed = question !== undefined && reviewed === snapshot
  const send = useQuestion()
  const delivery = useMutation({
    mutationFn: (body: DesignHandoff) => handoffDesign(projectId, revision, body),
    onSuccess: result => {
      clearAttempt()
      invalidateThreadLists(cache)
      invalidateEntries(cache, result.thread_id)
      if (result.action === 'ask' && result.ask) send.mutate({ thread: result.thread_id, ask: result.ask })
    },
    onError: error => {
      if (error instanceof ApiError && error.problem.kind === 'daemon') invalidateThreadLists(cache)
    },
  })
  const deliver = () => {
    if (!input || (ask && !confirmed) || delivery.isPending) return
    delivery.mutate({ ...input, command_id: commandIdFor(input) })
  }
  const receipt = delivery.data
  const lost = delivery.error instanceof ApiError && delivery.error.problem.kind === 'unreachable'
  return <section className="basis-full space-y-2 rounded-lg border border-accent-line/40 bg-muted/40 p-3 text-xs" aria-label="Planner handoff">
    <strong>Screen {revision.screen_id} · r{revision.screen_revision} · Design v{revision.revision}</strong>
    {revision.regions?.map(region => <p key={region.id}>{region.page} · <bdi>{region.label}</bdi></p>)}
    <Link to="/projects/$projectId/threads/$threadId" params={{ projectId, threadId: revision.design_thread_id }}
      className="block text-primary underline">Original designer conversation</Link>
    {receipt ? <>
      <p role="status">Reference delivered</p>
      {receipt.ask && <QuestionReceipt thread={receipt.thread_id} ask={receipt.ask} send={send} />}
      <Link to="/projects/$projectId/threads/$threadId" params={{ projectId, threadId: receipt.thread_id }}
        className="text-primary underline">Open Planner</Link>
    </> : <fieldset disabled={delivery.isPending} onChange={() => setReviewed(undefined)} className="flex flex-col gap-2">
      <label>Destination
        <select className={field + ' block w-full'} value={destination ? selected : ''} onChange={e => {
          choose(e.target.value); setModel(''); setMode(''); setEffort('')
        }}>
          <option value="" disabled>Choose a Planner</option>
          {planners.map(t => <option key={t.id} value={t.id}>{t.title} · {t.harness} · {t.id.slice(0, 7)}</option>)}
          {clis.map(h => <option key={h.kind} value={'new:' + h.kind}>New Planner · {h.label}</option>)}
        </select>
      </label>
      {listing.error && <ErrorLine error={listing.error} />}
      {harnesses.error && <ErrorLine error={harnesses.error} />}
      {pick && !destination && <p role="status">This Planner is no longer available. Choose another destination.</p>}
      <textarea dir="auto" aria-label="Note" placeholder="Optional note" className={field} value={note} onChange={e => setNote(e.target.value)} />
      <label><input type="checkbox" checked={ask} onChange={e => setAsk(e.target.checked)} /> Send and ask Planner</label>
      {ask && <>
        <textarea dir="auto" aria-label="Planner question" placeholder="What should the Planner review?" className={field}
          value={text} onChange={e => setText(e.target.value)} />
        <select className={field} aria-label="Planner model" value={active?.id ?? ''} onChange={e => { setModel(e.target.value); setEffort('') }}>
          {models.map(m => <option key={m.id} value={m.id}>{m.label}</option>)}
        </select>
        <select className={field} aria-label="Planner mode" value={currentMode?.id ?? ''} onChange={e => setMode(e.target.value)}>
          {modes.map(m => <option key={m.id} value={m.id}>{m.label}</option>)}
        </select>
        {efforts.length > 0 && <select className={field} aria-label="Planner effort" value={currentEffort?.id ?? ''} onChange={e => setEffort(e.target.value)}>
          {efforts.map(e => <option key={e.id} value={e.id}>{e.label}</option>)}
        </select>}
        {!cli && <p>Choose an available Planner CLI to ask a question.</p>}
        {session.isFetching && <p role="status">Loading the Planner’s settings…</p>}
        {session.error && <div className="space-y-1">
          <ErrorLine error={session.error} />
          <Button size="sm" variant="outline" onClick={() => void session.refetch()}>Refresh Planner settings</Button>
        </div>}
        {catalog.error && <ErrorLine error={catalog.error} />}
        {confirmed && <div role="group" aria-label="Review Planner question" className="space-y-1 rounded-md border border-border p-2">
          <p dir="auto">{planner?.title ?? `New Planner · ${cli?.label}`} · Design v{revision.revision}</p>
          <p>{active?.label} · {currentMode?.label} · {currentEffort?.label ?? 'Default effort'}</p>
          <p dir="auto" className="whitespace-pre-wrap">{question.text}</p>
          <p>A busy Planner will queue your question.</p>
        </div>}
      </>}
      {lost && <p role="status">Reference delivery unconfirmed. Retry with the same details to recover it.</p>}
      {delivery.error && <ErrorLine error={delivery.error} />}
      {ask && !confirmed
        ? <Button size="sm" disabled={!question} onClick={() => setReviewed(snapshot)}>Review question</Button>
        : <Button size="sm" disabled={!input} onClick={deliver}>
          {lost && JSON.stringify({ ...delivery.variables, command_id: undefined }) === snapshot
            ? 'Retry handoff' : ask ? 'Confirm and ask' : 'Send reference'}
        </Button>}
    </fieldset>}
    <Button variant="ghost" size="sm" disabled={delivery.isPending || send.isPending} onClick={close}>{receipt ? 'Close' : 'Cancel'}</Button>
  </section>
}

function validAsk(v: unknown): v is HandoffAsk {
  if (!v || typeof v !== 'object') return false
  const a = v as Record<string, unknown>
  return typeof a.command_id === 'string' && a.command_id.startsWith('handoff:') && typeof a.prompt === 'string' &&
    typeof a.model === 'string' && typeof a.mode === 'string' && (a.effort === null || typeof a.effort === 'string')
}

export function HandoffCard({ projectId, entry, readOnly }: { projectId: string; entry: ThreadEntry; readOnly?: boolean }) {
  const send = useQuestion()
  const card = entry.card
  const ask = !readOnly && card?.thread_id === entry.thread_id && card.action === 'ask' && validAsk(card.ask)
    ? card.ask : undefined
  const { data: destination } = useQuery({ ...threadQuery(entry.thread_id), enabled: !!ask })
  if (!card || typeof card.mockup_id !== 'string' || typeof card.revision !== 'number') return <p>{entry.body}</p>
  return <section className="surface-panel space-y-2 rounded-lg p-3 text-sm">
    <div className="flex items-center gap-2"><RoleIcon label="UI/UX Designer" role="ui_ux" iconKey="petals" tone="rose" />{entry.body}</div>
    {typeof card.note === 'string' && <p dir="auto">{card.note}</p>}
    {Array.isArray(card.tasks) && card.tasks.map(task => task?.ref &&
      <p key={`${task.ref.workflow_id}:${task.ref.version}:${task.ref.task}`}>
        {taskLabel(task.ref.task)} · v{task.ref.version} · <bdi>{task.title}</bdi>
      </p>)}
    <Link className="text-primary underline" to="/projects/$projectId/state" params={{ projectId }}
      search={{ view: 'mockups', mockup_id: card.mockup_id, revision: card.revision }}>Open design v{card.revision}</Link>
    {ask && destination?.project_id === projectId && destination.agent_role === 'planner' && !destination.removed_at &&
      <QuestionReceipt thread={entry.thread_id} ask={ask} send={send} />}
  </section>
}
