// One job: the conversation's messages — the durable entries in order, then
// whatever the running turn is saying.

import { cn } from 'cn'
import { Sparkles } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import type { EntryHistoryView } from './use-entry-history'
import { type HTMLAttributes, type ReactNode, memo, useMemo, useState, useSyncExternalStore } from 'react'
import { useQuery } from '@tanstack/react-query'
import type { Plan, PlanTask } from '@/api/workflows'
import type { MockupSelection } from '@/api/mockups'
import type { Choice } from '@/api/sessions'
import type { Operation, ThreadEntry } from '@/api/threads'
import { type HarnessPolicy, harnessesQuery, policyOf } from '@/api/harnesses'
import { ActivityMark } from '../activity-mark'
import { useMessages } from '@/i18n'
import { activityMessages } from './activity-messages'
import type { ActivityVisual } from './activity-visual'
import { conversationMessages } from './conversation-messages'
import { AYLUL_HARNESS } from './cli-picker'
import { Entry, ReplyText } from './entry'
import { ContextMark, type PlanningContextState } from './context-mark'
import { MessageActions } from './message-actions'
import { PassOn } from './pass-on'
import { decidingCards } from './plan-refs'
import { describeLabel } from './operational-label'
import type { SubagentCard, TodoItem, ToolFrame } from '@/stream'
import { TodoCard } from './todo-card'
import { type Row, type ToolStep, activityRows, allWait, liveSteps, stepsOf, withAsked, withLiveSteps } from './activity-rows'
import { ToolGroup, type ToolSource } from './tool-group'
import { type Block, turnBlocks } from './turn-blocks'
import { TurnBox, TurnHead, useBoxOpen } from './turn-box'
import { TurnProgress } from './turn-progress'
import { TurnStop } from './turn-stop'
import { boxKeys, type TranscriptItem, transcriptItems, type TurnBlock, withTurnNotes } from './transcript-items'
import { TranscriptWindow, useTranscriptState } from './transcript-window'
import { JumpToLatest } from './jump-to-latest'
import type { Cut, ShownReply } from './reply'
import { SubagentCardView } from './subagent-card'
import { copyText, noticeOf, silent, subagentOf } from './tool-text'
import { labelOf } from './turn-settings'

/** The words each state of the activity mark says to a screen reader. */
const ACTIVITY_KEYS = {
  thinking: 'actThinking', tool: 'actTool', writing: 'actWriting', waiting: 'actWaiting',
  completed: 'actCompleted', error: 'actError', idle: null,
} as const

const NO_ENTRIES: readonly ThreadEntry[] = []
const NO_CARDS: ReadonlySet<string> = new Set()
const NO_CUTS: readonly Cut[] = []
const NOTHING_ASKED: readonly string[] = []

export function Messages({
  entries,
  loading,
  reply: replyProp,
  running,
  thinking,
  activity,
  asked = activity?.asked ?? NOTHING_ASKED,
  label,
  operations,
  idleAfter = null,
  models,
  harness,
  forkFrom: forkFromProp,
  history,
  projectId,
  emptyText,
  readOnly = false,
  jumpable = !readOnly,
  onPointAt,
  subagents,
  onOpenSubagent,
  onOpenContext,
  onOpenMockup,
  tools,
  todos,
  toolSource,
}: {
  entries: readonly ThreadEntry[] | undefined
  projectId: string
  emptyText?: string
  readOnly?: boolean
  /** Offers the way back to the live end when the reader is away from it; none for a read-only surface. */
  jumpable?: boolean
  /** A task was clicked in a plan card. */
  onPointAt: (plan: Plan, task: PlanTask) => void
  /** The running turns' subagent cards as the stream last sent them. */
  subagents: readonly SubagentCard[]
  onOpenSubagent: (id: string) => void
  onOpenContext: (operationId: string) => void
  onOpenMockup?: (selection: MockupSelection) => void
  /** The running turn's tool calls as the stream last sent them, by call id. */
  tools: Readonly<Record<string, ToolFrame>>
  /** The running turn's task lists as the stream last sent them, by operation. */
  todos: Readonly<Record<string, readonly TodoItem[]>>
  /** The thread's turns, for what each asked for and was answered by. */
  operations: readonly Operation[] | undefined
  /** The newest turn, once nothing runs: if it stopped, what to do next is said there. */
  idleAfter?: string | null
  /** The session's models, for their labels. */
  models: readonly Choice[]
  /** The thread's harness kind, whose policy names a refused permission's modes. */
  harness: string
  /** Where a fork from the last message goes; `null` unless the thread is
   * known to be idle. */
  forkFrom: { projectId: string; threadId: string } | null
  /** The transcript's paging; given, it adds the controls that move the shown range. */
  history?: EntryHistoryView
  /** Where a tool row reads its input and output; none, and its rows do not open. */
  toolSource?: ToolSource
  /** The stream has not caught up yet: history is still arriving. */
  loading: boolean
  reply: ShownReply | null
  running: boolean
  /** A turn runs and has said nothing yet. */
  thinking: boolean
  /** The conversation's NYLRA state; given, it replaces the Thinking pill with one live tail. */
  activity?: ActivityVisual
  /** What the running turn waits for the person to allow, by title: a page without `activity` gives it here. */
  asked?: readonly string[]
  label: string | undefined
}) {
  const t = useMessages(conversationMessages)
  const say = useMessages(activityMessages)
  // An old link's window shows no live output and no fork: they belong to the head, which lies beyond it.
  const detached = history?.hasNewer === true
  const reply = detached ? null : replyProp
  const forkFrom = detached ? null : forkFromProp
  const stateId = toolSource?.id ?? 'transcript'
  const transcript = useTranscriptState(stateId)
  // The reader opening or folding a box changes which items there are.
  useSyncExternalStore(transcript.subscribe, transcript.version)
  const [unavailable, setUnavailable] = useState(false)

  // An entry that takes over from the streamed reply is already on screen as
  // that reply's text: it must not fade in again. Recorded while the reply
  // shows, well before the entry replaces it (state adjusted during render,
  // React's pattern for remembering what an earlier render saw).
  const [handedOver, setHandedOver] = useState<ReadonlySet<number>>(() => new Set())
  const newlyHidden = [...(reply?.hidden ?? [])].filter((ordinal) => !handedOver.has(ordinal))
  if (newlyHidden.length > 0) setHandedOver(new Set([...handedOver, ...newlyHidden]))

  // The hidden ordinals as a string, so a delta that changes nothing here
  // leaves the shown entries, and so the rows, the same objects.
  const hiddenKey = [...(reply?.hidden ?? [])].join(',')
  const hidden = useMemo(
    () => new Set(hiddenKey === '' ? [] : hiddenKey.split(',').map(Number)),
    [hiddenKey],
  )
  const shown = useMemo(
    () => (entries ?? NO_ENTRIES).filter((entry) => !hidden.has(entry.ordinal) && !silent(entry)),
    [entries, hidden],
  )
  // The reply's text sits between the entries where it was cut, so a turn's
  // calls stay between the paragraphs they ran between, as after it ends.
  const cuts = reply === null || reply.cuts.length === 0 ? NO_CUTS : reply.cuts
  const written = useMemo(() => activityRows(shown, cuts), [shown, cuts])
  const frames = useMemo(() => Object.values(tools), [tools])
  const turnOp = frames.at(-1)?.op
  const live = useMemo(
    () => (turnOp === undefined || detached ? [] : withAsked(liveSteps(frames, entries ?? NO_ENTRIES, turnOp, !running), asked)),
    [frames, entries, turnOp, running, detached, asked],
  )
  // The turn's unwritten calls join the written rows.
  const rows = useMemo(() => withLiveSteps(written, live, shown, turnOp), [written, live, shown, turnOp])
  // A list the entries already hold draws as that entry, never twice.
  const liveLists = detached ? [] : Object.entries(todos).filter(
    ([op]) => !(entries ?? NO_ENTRIES).some((e) => e.kind === 'TodoList' && e.operation_id === op),
  )
  const operational = label === undefined || detached ? null : describeLabel(label, say)
  const answered = answeredNotes(shown, operations ?? [], models, t)
  const forkAt = forkAnchor(entries ?? [], shown)
  const harnesses = useQuery(harnessesQuery).data
  const policy = policyOf(harnesses, harness)
  const turnByOrdinal = useMemo(() => new Map(entries?.map(entry => [entry.ordinal, entry.operation_id])), [entries])
  const turnCards = detached ? [] : runningCards(entries ?? [], subagents)
  const operationsById = useMemo(() => new Map(operations?.map(op => [op.id, op])), [operations])
  const working = activity?.operationId == null ? undefined : operationsById.get(activity.operationId)
  const invocationOf = (entry: ThreadEntry) =>
    entry.operation_id == null ? undefined : operationsById.get(entry.operation_id)?.invocation

  // A window short of the newest entries may miss the card that decides.
  const deciding = useMemo(() => readOnly || detached ? NO_CARDS : decidingCards(entries ?? NO_ENTRIES), [readOnly, detached, entries])

  // A Planner turn's notice, tools and in-between text fold into one box; AYLUL's do not.
  const runningOp = running ? (turnOp ?? shown.at(-1)?.operation_id ?? null) : null
  const blocks = useMemo<Block[]>(
    () => harness === AYLUL_HARNESS
      ? rows.map((row) => ({ kind: 'row', row }))
      : turnBlocks(rows, runningOp, entries ?? NO_ENTRIES),
    [rows, runningOp, entries, harness],
  )
  // Callers pass a fresh object each render; the rows are memoised on a stable one.
  const sourceKind = toolSource?.kind
  const sourceId = toolSource?.id
  const source = useMemo<ToolSource | undefined>(
    () => (sourceKind === undefined || sourceId === undefined ? undefined : { kind: sourceKind, id: sourceId }),
    [sourceKind, sourceId],
  )
  const forkOf = (id: string) => forkFrom !== null && forkAt !== null && id === forkAt.shownId
    ? { forkProjectId: forkFrom.projectId, forkThreadId: forkFrom.threadId, forkEntryId: forkAt.entryId }
    : {}
  const drawRow = (row: Row, inTurn = false, steps: readonly ToolStep[] | null = null, closesRun = true) => row.kind === 'text' ? (
    <Wrap inTurn={inTurn} key={row.key}>
      <ReplyText text={row.text} />
    </Wrap>
  ) : row.kind === 'tools' ? (
    <ToolRow
      key={steps === null ? row.key : `${row.key}#${steps[0]?.key}`}
      row={steps === null ? row : { ...row, steps: [...steps] }}
      answered={answered.get(row.steps.at(-1)?.key ?? row.key)}
      toolSource={source}
      inTurn={inTurn}
      copy={closesRun ? (steps === null ? undefined : row.steps) : null}
      {...(closesRun ? forkProps(row, forkFrom, forkAt) : {})}
    />
  ) : (
    <EntryRow
      key={row.entry.id}
      entry={row.entry}
      inTurn={inTurn}
      policy={policy}
      requestedMode={invocationOf(row.entry)?.requested_mode ?? null}
      planningContext={harness === AYLUL_HARNESS ? null : invocationOf(row.entry)?.planning_context ?? null}
      projectId={projectId}
      readOnly={readOnly}
      decides={deciding.has(row.entry.id)}
      onPointAt={onPointAt}
      onOpenSubagent={onOpenSubagent}
      onOpenContext={onOpenContext}
      onOpenMockup={onOpenMockup}
      answered={answered.get(row.entry.id)}
      {...forkOf(row.entry.id)}
    />
  )

  const extra = (key: string, node: ReactNode): TranscriptItem => ({ key, type: 'extra', ordinals: [], node })
  const lead: TranscriptItem[] = []
  if (history?.hasOlder === true) {
    lead.push(extra('older', (
      <div className="flex justify-center">
        <Button type="button" size="sm" variant="ghost" disabled={history.loadingOlder}
          onClick={() => void history.loadOlder()}>
          {history.loadingOlder ? t('loadingOlder') : t('loadOlder')}
        </Button>
      </div>
    )))
  }
  if (loading) {
    lead.push(extra('loading', <SkeletonContent label={t('loadingHistory')} layout={shown.length === 0 ? 'conversation' : 'rows'} />))
  }
  if (!loading && shown.length === 0 && reply === null && !running) {
    lead.push(extra('empty', (
      <div className="surface-panel my-12 flex flex-col items-center justify-center gap-3 rounded-2xl px-6 py-14 text-center">
        <div className="flex size-12 items-center justify-center rounded-2xl border border-accent-line/35 bg-accent/15">
          <Sparkles aria-hidden className="size-5 text-accent-line" />
        </div>
        <p className="text-sm font-medium text-muted-foreground">
          {emptyText ?? (harness === AYLUL_HARNESS
            ? t('askAylulAnything')
            : t('askPlannerAbout'))}
        </p>
      </div>
    )))
  }
  // What the newest turn has said and not written yet.
  const unwritten: TranscriptItem[] = []
  if (reply !== null && reply.tail !== '') unwritten.push(extra('reply', <ReplyText text={reply.tail} live={reply.live} />))
  for (const [op, items] of liveLists) unwritten.push(extra(`todos-${op}`, <div data-entry-kind="todos"><TodoCard items={items} /></div>))
  for (const card of turnCards) {
    unwritten.push(extra(`subagent-${card.id}`, <div data-entry-kind="subagent"><SubagentCardView card={card} onOpen={onOpenSubagent} /></div>))
  }
  const notes = new Map((operations ?? []).filter(op => op.stop_cause != null).map(op => [op.id, extra(`stop-${op.id}`, (
    <TurnStop operation={op} harness={harness} label={harnesses?.find(known => known.kind === harness)?.label ?? harness}
      newest={op.id === idleAfter && !detached} entries={entries ?? NO_ENTRIES} cut={history?.hasOlder === true} />
  ))]))
  const extras: TranscriptItem[] = []
  if (activity === undefined && thinking && !detached) {
    extras.push(extra('waiting', (
      <div className="inline-flex w-fit items-center gap-2.5 rounded-full border border-accent-line/30 bg-accent/10 px-3.5 py-1.5">
        <span className="size-2 animate-pulse rounded-full bg-accent-line motion-reduce:animate-none" />
        <span className="text-xs font-medium text-accent-foreground">{t('thinking')}</span>
      </div>
    )))
  }
  if (activity?.showTail === true && !detached) {
    extras.push(extra('activity', (
      <div data-activity-tail className="flex h-[33px] items-center">
        <ActivityMark key={`${activity.operationId}:${activity.state}`} state={activity.state} size={33} />
        <span className="sr-only" role="status">{activity.state === 'idle' ? null : t(ACTIVITY_KEYS[activity.state])}</span>
        {running && <TurnProgress since={working?.started_at ?? working?.created_at} waiting={activity.state === 'waiting'}
          step={live.findLast(step => step.status === 'pending' || step.status === 'in_progress')} />}
      </div>
    )))
  }
  if (running && !detached && operational !== null) {
    extras.push(extra('label', (
      <div className="inline-flex w-fit items-center gap-2 rounded-full border border-accent-line/20 bg-card px-3 py-1 text-xs text-accent-foreground">
        <operational.icon className="size-3.5 text-accent-line" />
        {operational.text}
      </div>
    )))
  }
  if (history?.hasNewer === true) {
    extras.push(extra('newer', (
      <div className="flex flex-wrap items-center justify-center gap-2">
        {activity?.state === 'waiting' && (
          <span role="status" className="text-xs text-accent-foreground">{t('requestWaiting')}</span>
        )}
        <Button type="button" size="sm" variant="ghost" onClick={() => void history.loadNewer()}>{t('loadNewer')}</Button>
      </div>
    )))
  }
  if (history?.rangeError != null) {
    extras.push(extra('range-error', <ErrorLine error={history.rangeError} onRetry={() => void history.refetch()} />))
  }
  if (unavailable) extras.push(extra('unavailable', <p role="status" className="text-sm text-muted-foreground">{t('messageUnavailable')}</p>))

  const isOpen = (block: TurnBlock) => transcript.choice(boxKeys(block)) ?? block.live
  const items = [
    ...withTurnNotes(transcriptItems(blocks, unwritten, { isOpen, lead }), notes, ordinal => turnByOrdinal.get(ordinal), detached),
    ...extras,
  ]

  const renderItem = (item: TranscriptItem): ReactNode => {
    switch (item.type) {
      case 'extra': return item.node
      case 'row': return drawRow(item.row)
      case 'turn': return (
        <div data-entry-kind="turn">
          <TurnBox summary={item.block.summary} live={item.block.live} waits={boxWaits(item.block)} ordinals={item.block.ordinals} stateKeys={boxKeys(item.block)}>
            {item.block.inside.map((row) => drawRow(row, true))}
          </TurnBox>
        </div>
      )
      case 'turn-head': return <BoxHead block={item.block} />
      case 'turn-member': return (
        <div className={cn('surface-panel border-y-0 px-3 py-2', item.last ? 'rounded-b-xl border-b pb-3' : 'rounded-none')}>
          <ol>{drawRow(item.row, true, item.steps, item.closesRun)}</ol>
        </div>
      )
    }
  }

  return (
    <TranscriptWindow
      items={items}
      renderItem={renderItem}
      history={history}
      threadId={stateId}
      state={transcript}
      unavailable={setUnavailable}
      // Away from the live end of a conversation the person can write in: a way back to it.
      overlay={({ detached: away, jump }) => (away || history?.hasNewer === true) && jumpable && items.length > 0
        ? <JumpToLatest state={activity?.showTail === true ? activity.state : 'idle'} onJump={jump} /> : null}
      // An entry that takes over from the streamed text is already on screen: it does not fade in.
      quiet={(item) => item.type === 'row' && item.row.kind === 'entry' && handedOver.has(item.row.entry.ordinal)}
    />
  )
}

/** Nothing in the box runs: what is open in it waits for the person. */
const boxWaits = (block: TurnBlock) => allWait(stepsOf(block.inside))

/** The header of a large open box, whose rows are items of their own. */
function BoxHead({ block }: { block: TurnBlock }) {
  const [open, toggle] = useBoxOpen(boxKeys(block), block.live, block.ordinals)
  return (
    <div data-entry-kind="turn" className="surface-panel rounded-t-xl border-b-0 p-3">
      <TurnHead summary={block.summary} live={block.live} waits={boxWaits(block)} open={open} onToggle={toggle} />
    </div>
  )
}

/** One row of the transcript, or of a box's list. */
function Wrap({ inTurn, children, ...rest }: { inTurn: boolean; children: ReactNode } & HTMLAttributes<HTMLElement>) {
  return inTurn ? <li {...rest}>{children}</li> : <div {...rest}>{children}</div>
}

/** A run of tool calls with its note. */
function ToolRow({
  row,
  answered,
  toolSource,
  inTurn,
  copy,
  forkProjectId,
  forkThreadId,
  forkEntryId,
}: {
  row: Extract<Row, { kind: 'tools' }>
  answered: string | undefined
  toolSource: ToolSource | undefined
  /** Drawn inside a turn box: the rows without their own summary. */
  inTurn: boolean
  /** Copy's steps when this holds a part of a run; `null` when the run's last part carries the actions. */
  copy: readonly ToolStep[] | null | undefined
  forkProjectId?: string
  forkThreadId?: string
  forkEntryId?: string
}) {
  return (
    <Wrap inTurn={inTurn} data-entry-kind='tool' className='group space-y-1.5'>
      <ToolGroup
        steps={row.steps}
        {...(copy === undefined ? {} : { copy })}
        {...(toolSource === undefined ? {} : { source: toolSource })}
        inTurn={inTurn}
        ordinals={row.steps.flatMap((step) => (step.ordinal === null ? [] : [step.ordinal])).join(',')}
        {...(forkProjectId !== undefined && forkThreadId !== undefined && forkEntryId !== undefined
          ? { forkProjectId, forkThreadId, forkEntryId }
          : {})}
      />
      {answered !== undefined && <p className='text-xs text-faint-foreground'>{answered}</p>}
    </Wrap>
  )
}

/** The fork point a row carries when its last step is the fork anchor. */
function forkProps(
  row: Extract<Row, { kind: 'tools' }>,
  forkFrom: { projectId: string; threadId: string } | null,
  forkAt: { shownId: string; entryId: string } | null,
) {
  return forkFrom !== null && forkAt !== null && row.steps.at(-1)?.key === forkAt.shownId
    ? { forkProjectId: forkFrom.projectId, forkThreadId: forkFrom.threadId, forkEntryId: forkAt.entryId }
    : {}
}

/** One durable entry with its note and actions. Memoised: a streamed delta
 * re-renders the list, and a long thread's entries (markdown, a plan's graph)
 * must not be drawn again for each one. */
const EntryRow = memo(function EntryRow({
  entry,
  inTurn,
  policy,
  requestedMode,
  planningContext,
  projectId,
  readOnly,
  decides,
  onPointAt,
  onOpenSubagent,
  onOpenContext,
  onOpenMockup,
  answered,
  forkProjectId,
  forkThreadId,
  forkEntryId,
}: {
  entry: ThreadEntry
  /** Drawn in a box's list: a list item rather than a block. */
  inTurn: boolean
  policy: HarnessPolicy
  requestedMode: string | null
  planningContext: PlanningContextState | null
  projectId: string
  readOnly: boolean
  decides: boolean
  onPointAt: (plan: Plan, task: PlanTask) => void
  onOpenSubagent: (id: string) => void
  onOpenContext: (operationId: string) => void
  onOpenMockup?: (selection: MockupSelection) => void
  answered: string | undefined
  /** Where a fork from this row goes; set on the fork anchor only, as plain
   * values so that a new object each render does not redraw the row. */
  forkProjectId?: string
  forkThreadId?: string
  forkEntryId?: string
}) {
  const forkPoint =
    forkProjectId === undefined || forkThreadId === undefined || forkEntryId === undefined
      ? undefined
      : { projectId: forkProjectId, threadId: forkThreadId, entryId: forkEntryId }
  const operationId = entry.operation_id
  const fromPerson = entry.kind === 'UserMessage' && noticeOf(entry) === null
  return (
    <Wrap inTurn={inTurn} id={`entry-${entry.ordinal}`} data-entry-kind={entry.kind} className="group space-y-1.5">
      <Entry
        entry={entry}
        policy={policy}
        requestedMode={requestedMode}
        projectId={projectId}
        readOnly={readOnly}
        decides={decides}
        onPointAt={onPointAt}
        onOpenSubagent={onOpenSubagent}
        onOpenMockup={onOpenMockup}
      />
      {answered !== undefined && <p className="text-xs text-faint-foreground">{answered}</p>}
      <div className={cn('flex flex-wrap items-center gap-2', fromPerson && 'justify-end')}>
        {!readOnly && fromPerson && planningContext !== null && operationId != null &&
          <ContextMark state={planningContext} onOpen={() => onOpenContext(operationId)} />}
        <MessageActions text={copyText(entry)} forkPoint={forkPoint}
          readId={entry.kind === 'AgentMessage' ? entry.id : undefined} />
        {!readOnly && <PassOn reply={entry} newest={forkPoint !== undefined} />}
      </div>
    </Wrap>
  )
})

/** The running turn's subagents that no entry holds yet; a written one draws
 * as its entry, in place. */
function runningCards(entries: readonly ThreadEntry[], live: readonly SubagentCard[]): SubagentCard[] {
  const written = new Set<string>()
  for (const entry of entries) {
    const card = subagentOf(entry)
    if (card !== null) written.add(card.id)
  }
  return live.filter((card) => !written.has(card.id))
}

/** The daemon requires the real last entry, even if hidden; show Fork on the last visible entry. */
function forkAnchor(
  entries: readonly ThreadEntry[],
  shown: readonly ThreadEntry[],
): { shownId: string; entryId: string } | null {
  const last = entries.at(-1)
  const lastShown = shown.at(-1)
  if (last === undefined || lastShown === undefined) return null
  const after = entries.slice(entries.findIndex((e) => e.id === lastShown.id) + 1)
  return after.every(silent) ? { shownId: lastShown.id, entryId: last.id } : null
}

/** Attach a model substitution note to the turn's last visible entry so it appears only once. */
function answeredNotes(
  entries: readonly ThreadEntry[],
  operations: readonly Operation[],
  models: readonly Choice[],
  t: (key: 'askedAnswered', values: { asked: string; answered: string }) => string,
): Map<string, string> {
  const last = new Map<string, string>()
  for (const entry of entries) {
    if (entry.operation_id !== null) last.set(entry.operation_id, entry.id)
  }
  const notes = new Map<string, string>()
  for (const operation of operations) {
    const entryId = last.get(operation.id)
    const invocation = operation.invocation
    if (entryId === undefined || invocation == null) continue
    const { requested_model: requested, observed_model: observed } = invocation
    // The request names the harness's option ("sonnet"), the answer a model
    // id ("claude-sonnet-5"): an id that contains the option is the same one.
    if (observed === null || observed.includes(requested)) continue
    notes.set(entryId, t('askedAnswered', { asked: labelOf(models, requested), answered: observed }))
  }
  return notes
}
