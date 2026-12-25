// One job: Agent Mode's board. The prompt, steps, task list, subagents, model
// and context of the conversation, drawn from what the client already holds.

import { Activity, Bot, CheckCircle2, CircleDot, Code2, LoaderCircle, Sparkles } from 'lucide-react'
import { cn } from 'cn'
import { useMemo, useState } from 'react'
import type { ThreadEntry } from '@/api/threads'
import type { SubagentCard, TodoItem, ToolFrame } from '@/stream'
import { Panel } from '@/components/ui/panel'
import { Planned } from '@/components/ui/planned'
import { useMessages } from '@/i18n'
import { activityMessages } from './activity-messages'
import { conversationMessages } from './conversation-messages'
import { statusText } from './status-text'
import { AgentConsole } from './agent-console'
import { activityRows, currentTodos, liveSteps, stepsOf, withAsked, withLiveSteps } from './activity-rows'
import { stepLine } from './activity-text'
import type { ActivityVisual } from './activity-visual'
import { StatusBadge } from './status-badge'
import { StepWaits } from './step-waits'
import { SubagentCardView } from './subagent-card'
import { duration } from './subagent-text'
import { TodoCard } from './todo-card'
import { silent, subagentOf } from './tool-text'
import type { Turn } from './turn-state'
import { type ContextFigures, contextShown, formatTokens } from './usage'

const STAGES = ['stagePlan', 'stageAnalyze', 'stageExecute', 'stageVerify', 'stageDeliver'] as const

const NO_ENTRIES: readonly ThreadEntry[] = []
const NOTHING_ASKED: readonly string[] = []

export function AgentBoard({
  title,
  projectName,
  agentLabel,
  modelLabel,
  entries,
  tools,
  todos,
  subagents,
  running,
  latest,
  thinking,
  activity,
  label,
  context,
  onOpenSubagent,
}: {
  title: string
  projectName: string
  /** The agent or the CLI that runs the turns. */
  agentLabel: string
  modelLabel: string
  entries: readonly ThreadEntry[] | undefined
  tools: Readonly<Record<string, ToolFrame>>
  todos: Readonly<Record<string, readonly TodoItem[]>>
  /** The running turn's subagent cards as the stream last sent them. */
  subagents: readonly SubagentCard[]
  running: Turn | null
  latest: Turn | null
  thinking: boolean
  /** The conversation's NYLRA state; the board shows it as a still badge mark, never an animated tail. */
  activity?: ActivityVisual
  /** What the running turn says it is doing. */
  label: string | undefined
  context: ContextFigures | null
  onOpenSubagent: (id: string) => void
}) {
  const t = useMessages(conversationMessages)
  const say = useMessages(activityMessages)
  const [picked, setPicked] = useState<string | null>(null)
  const all = entries ?? NO_ENTRIES
  const shown = useMemo(() => all.filter((entry) => !silent(entry)), [all])
  const frames = useMemo(() => Object.values(tools), [tools])
  const turnOp = frames.at(-1)?.op
  // The turn's tool calls as the stream sent them, in the order Core first saw each one.
  const turnTools = useMemo(
    () =>
      frames
        .filter((f) => f.op === turnOp)
        .sort((a, b) => Date.parse(a.startedAt) - Date.parse(b.startedAt) || a.id.localeCompare(b.id)),
    [frames, turnOp],
  )
  const asked = activity?.asked ?? NOTHING_ASKED
  const steps = useMemo(() => {
    const live = turnOp === undefined ? [] : withAsked(liveSteps(frames, all, turnOp, running === null), asked)
    return stepsOf(withLiveSteps(activityRows(shown), live, shown, turnOp))
  }, [shown, frames, all, turnOp, running, asked])
  const list = useMemo(() => currentTodos(todos, all), [todos, all])
  const cards = useMemo(() => {
    const byId = new Map<string, SubagentCard>()
    for (const entry of all) {
      const card = subagentOf(entry)
      if (card !== null) byId.set(card.id, card)
    }
    for (const card of subagents) if (!byId.has(card.id)) byId.set(card.id, card)
    return [...byId.values()]
  }, [all, subagents])
  const prompt = all.findLast((e) => e.kind === 'UserMessage' && e.body.trim() !== '')?.body ?? null

  // A count of the steps Core reported, never a percent: a turn's steps are not
  // known ahead, so a share of them done would claim a progress Core never sent.
  const done = steps.filter((s) => s.status === 'completed').length
  const active =
    steps.find((s) => s.key === picked) ??
    steps.find((s) => s.status === 'in_progress' || s.status === 'pending') ??
    steps.at(-1) ??
    null
  const ctx = context === null ? null : contextShown(context.contextUsed, context.contextWindow)
  const operational = running !== null || thinking ? label : undefined

  return (
    <div className="min-h-0 flex-1 overflow-y-auto px-6 py-5">
      <div className="mx-auto flex max-w-6xl flex-col gap-5">
        <Panel role="region" aria-label={t('task')} className="p-5">
          <div className="flex flex-wrap items-start justify-between gap-4">
            <div className="flex min-w-0 items-start gap-4">
              <div
                className="flex size-12 shrink-0 items-center justify-center rounded-2xl border border-accent-line/40 bg-accent/15"
              >
                <Code2 aria-hidden className="size-6 text-accent-line" />
              </div>
              <div className="min-w-0 space-y-1">
                <div className="flex flex-wrap items-center gap-2">
                  <h2
                    dir="auto"
                    className="truncate text-base font-semibold tracking-tight text-foreground"
                  >
                    {title}
                  </h2>
                  <span
                    className="rounded-md border border-accent-line/25 bg-accent/10 px-2 py-0.5 text-2xs font-medium text-accent-foreground"
                  >
                    {projectName}
                  </span>
                  <span
                    className="rounded-md border border-border bg-card px-2 py-0.5 font-mono text-2xs text-muted-foreground"
                  >
                    {agentLabel}
                  </span>
                </div>
                {prompt !== null && (
                  <p
                    dir="auto"
                    className="line-clamp-2 max-w-2xl text-xs leading-relaxed text-muted-foreground"
                  >
                    {prompt}
                  </p>
                )}
              </div>
            </div>
            <div className="flex items-center gap-3">
              <div
                className="flex items-center gap-2 rounded-xl border border-accent-line/25 bg-card px-3 py-1.5 text-xs"
              >
                <Sparkles aria-hidden className="size-3.5 text-warning" />
                <span className="text-muted-foreground">{t('modelColon')}</span>
                <span className="font-medium text-foreground">{modelLabel}</span>
              </div>
              <StatusBadge running={running} latest={latest} activity={activity} />
            </div>
          </div>

          <Planned
            className="mt-5"
            title={t('runStages')}
            reason={t('plannedStages')}
          >
            <ol className="grid grid-cols-5 gap-2">
              {STAGES.map((stage, index) => (
                <li
                  key={stage}
                  className="flex items-center gap-2.5 rounded-xl border border-accent-line/15 bg-background/70 px-3 py-2 text-xs text-muted-foreground"
                >
                  <CircleDot aria-hidden className="size-4 shrink-0 text-accent-line/50" />
                  <span className="min-w-0">
                    <span className="block truncate font-semibold">{t(stage)}</span>
                    <span className="block truncate text-2xs opacity-75">{t('stageN', { n: index + 1 })}</span>
                  </span>
                </li>
              ))}
            </ol>
          </Planned>
        </Panel>

        <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
          <div className="flex flex-col gap-5 lg:col-span-7">
            <Panel role="region" aria-label={t('agentExecutionLabel')}>
              <div
                className="mb-3 flex items-center justify-between gap-2 border-b border-accent-line/15 pb-3"
              >
                <div className="flex items-center gap-2">
                  <Activity aria-hidden className="size-4 text-accent-line" />
                  <h3 className="text-xs font-semibold tracking-wider text-foreground uppercase">
                    {t('agentExecution')}
                  </h3>
                </div>
                {steps.length > 0 && (
                  <span
                    className="rounded-md border border-accent-line/20 bg-accent/10 px-2 py-0.5 font-mono text-2xs text-accent-foreground"
                  >
                    {t('stepsDone', { done, total: steps.length })}
                  </span>
                )}
              </div>

              {steps.length === 0 ? (
                <p
                  className="rounded-xl border border-border/50 bg-background/50 p-6 text-center text-xs text-muted-foreground"
                >
                  {running !== null || thinking
                    ? t('noToolYet')
                    : t('noToolSteps')}
                </p>
              ) : (
                <div className="grid grid-cols-1 gap-4 md:grid-cols-12">
                  <ul className="max-h-64 space-y-1.5 overflow-y-auto pe-1 md:col-span-6">
                    {steps.map((step, i) => {
                      const ms =
                        step.startedAt !== null && step.finishedAt !== null
                          ? Date.parse(step.finishedAt) - Date.parse(step.startedAt)
                          : null
                      return (
                        <li key={step.key}>
                          <button
                            type="button"
                            aria-pressed={active?.key === step.key}
                            onClick={() => setPicked(step.key)}
                            className={cn(
                              'flex w-full items-center justify-between gap-2 rounded-xl border px-3 py-2 text-start text-xs transition-colors',
                              active?.key === step.key
                                ? 'border-accent-line/45 bg-accent/15 text-foreground'
                                : 'border-border/50 bg-background/60 text-muted-foreground hover:border-accent-line/25 hover:text-foreground',
                            )}
                          >
                            <span className="flex min-w-0 items-center gap-2">
                              {step.status === 'completed' ? (
                                <CheckCircle2
                                  aria-hidden
                                  className="size-3.5 shrink-0 text-success"
                                />
                              ) : step.waits === true ? <StepWaits /> : step.status === 'in_progress' || step.status === 'pending' ? (
                                <LoaderCircle
                                  aria-hidden
                                  className="size-3.5 shrink-0 animate-spin text-accent-line motion-reduce:animate-none"
                                />
                              ) : (
                                <CircleDot
                                  aria-hidden
                                  className="size-3.5 shrink-0 text-warning"
                                />
                              )}
                              <span dir="auto" className="truncate font-medium">
                                {i + 1}. {stepLine(step, say).text}
                              </span>
                            </span>
                            {ms !== null && ms >= 100 && (
                              <span className="shrink-0 font-mono text-2xs text-faint-foreground">
                                {duration(ms, say)}
                              </span>
                            )}
                          </button>
                        </li>
                      )
                    })}
                  </ul>

                  <div
                    className="rounded-xl border border-accent-line/25 bg-card/90 p-3.5 md:col-span-6"
                  >
                    {active !== null && (
                      <div className="space-y-2.5">
                        <span
                          className="inline-flex items-center gap-1.5 rounded-md border border-accent-line/30 bg-accent/15 px-2 py-0.5 text-2xs font-medium text-accent-foreground"
                        >
                          <Code2 aria-hidden className="size-3" />
                          {t('currentStep')}
                        </span>
                        <p dir="auto" className="text-xs font-semibold text-foreground">
                          {stepLine(active, say).text}
                        </p>
                        {active.target !== null && (
                          <p
                            className="truncate rounded-lg border border-accent-line/15 bg-background px-2.5 py-1.5 font-mono text-2xs text-accent-foreground"
                          >
                            {active.target}
                          </p>
                        )}
                        {operational !== undefined && (
                          <p className="text-2xs text-muted-foreground">{t('statusLine', { status: operational })}</p>
                        )}
                      </div>
                    )}
                  </div>
                </div>
              )}
            </Panel>

            <AgentConsole steps={steps} />
          </div>

          <div className="flex flex-col gap-5 lg:col-span-5">
            {list.length > 0 && <TodoCard items={list} />}

            <Panel role="region" aria-label={t('subagents')} className="space-y-3">
              <div className="flex items-center gap-2">
                <Bot aria-hidden className="size-4 text-accent-line" />
                <h3 className="text-xs font-semibold tracking-wider text-foreground uppercase">
                  {t('subagents')}
                </h3>
              </div>
              {cards.length === 0 ? (
                <p className="text-xs text-muted-foreground">{t('noSubagents')}</p>
              ) : (
                cards.map((card) => (
                  <SubagentCardView
                    key={card.id}
                    card={card}
                    onOpen={onOpenSubagent}
                  />
                ))
              )}
            </Panel>

            <Panel role="region" aria-label={t('context')} className="space-y-3">
              <h3 className="text-xs font-semibold tracking-wider text-foreground uppercase">{t('context')}</h3>
              {ctx === null ? (
                <p className="text-xs text-muted-foreground">{t('noContextFigures')}</p>
              ) : (
                <>
                  <p className="font-mono text-xs text-foreground tabular-nums">
                    {t('tokensUsed', { used: formatTokens(ctx.used), window: formatTokens(ctx.window), percent: ctx.percent })}
                  </p>
                  <div
                    aria-hidden
                    className="h-2 w-full overflow-hidden rounded-full bg-background p-0.5"
                  >
                    <div
                      className="h-full rounded-full bg-accent-line"
                      style={{ width: `${Math.min(ctx.percent, 100)}%` }}
                    />
                  </div>
                </>
              )}
              <Planned
                title={t('contextPerOperation')}
                reason={t('plannedSpent')}
              />
            </Panel>

            <Panel role="region" aria-label={t('activeTools')} className="space-y-3">
              <h3 className="text-xs font-semibold tracking-wider text-foreground uppercase">
                {t('activeTools')}
              </h3>
              {turnTools.length === 0 ? (
                <p className="text-xs text-muted-foreground">{t('noToolCalls')}</p>
              ) : (
                <ul className="flex flex-wrap gap-2">
                  {turnTools.map((frame) => (
                    <li
                      key={frame.id}
                      data-status={frame.status}
                      className="flex items-center gap-1.5 rounded-lg border border-border/60 px-2.5 py-1 text-xs"
                    >
                      <CircleDot aria-hidden className="size-3 text-accent-line" />
                      <span className="font-medium text-foreground">{frame.tool ?? frame.kind}</span>
                      <span className="text-muted-foreground">· {statusText(frame.status, t)}</span>
                    </li>
                  ))}
                </ul>
              )}
            </Panel>
          </div>
        </div>
      </div>
    </div>
  )
}
