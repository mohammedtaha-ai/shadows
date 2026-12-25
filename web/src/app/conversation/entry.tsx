import { HandoffCard } from '../design-handoff'
import { DesignTargetSuggestion } from './design-target-suggestion'
// One job: how one durable thread entry reads in the conversation — a
// message, a subagent's card, a plan card, or a system line. Tool calls are
// drawn as groups by `ToolGroup`.

import { cn } from 'cn'
import { CircleCheck, Scissors, ShieldX } from 'lucide-react'
import { Suspense, lazy } from 'react'
import { Link } from '@tanstack/react-router'
import type { MockupSelection } from '@/api/mockups'
import { type Plan, type PlanTask } from '@/api/workflows'
import { attachmentUrl, type ThreadEntry, wasCut } from '@/api/threads'
import { readTodoList } from '@/stream'
import { type HarnessPolicy, modeLabel } from '@/api/harnesses'
import { ImageZoom } from './image-zoom'
import { PassedFrom } from './pass-on'
import { useOptionWords } from './permission-words'
import { PlanApprovedLine } from './plan-approved-line'
import { PlanCard } from './plan-card'
import { SubagentCardView } from './subagent-card'
import { MapProposalCard, RoadmapProposalCard, VisionProposalCard } from '@/app/design'
import { DecisionProposalCard } from './decision-proposal-card'
import { TodoCard } from './todo-card'
import { NoticeItem } from './notice-item'
import { noticeOf, subagentOf } from './tool-text'
import { saidNo } from './turn-blocks'
import { PermissionCard } from './permission-card'
import { PersonQuestionCard } from './person-question-card'
import { ProjectChangeLine } from './project-change'
import { DesignSessionCard, DesignSessionMessage } from './design-session-card'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { conversationMessages } from './conversation-messages'
import { useSettingNames } from '@/app/setting-names'

// Streamdown and its code highlighting are most of this app's weight, so they
// are a chunk of their own, and not in the one every screen waits for. The
// load starts when this module does, so by the time a reply arrives it has
// usually landed; until it has, the reply shows as plain text.
const loadReplyText = () => import('./reply-text')
const LazyReplyText = lazy(async () => ({ default: (await loadReplyText()).ReplyText }))
void loadReplyText()

/** A reply's markdown, as plain text until its renderer's chunk lands. */
export function ReplyText({ text, live = false }: { text: string; live?: boolean }) {
  return (
    <Suspense
      fallback={
        <p
          dir="auto"
          className="font-serif text-[15px] leading-7 text-start whitespace-pre-wrap text-foreground [unicode-bidi:plaintext]"
        >
          {text}
        </p>
      }
    >
      <LazyReplyText text={text} live={live} />
    </Suspense>
  )
}

export function Entry({
  entry,
  policy,
  requestedMode,
  projectId,
  readOnly,
  decides = false,
  onPointAt,
  onOpenSubagent,
  onOpenMockup,
}: {
  entry: ThreadEntry
  policy: HarnessPolicy
  /** The mode the entry's turn asked for, when known. */
  requestedMode: string | null
  projectId: string
  readOnly?: boolean
  /** A plan's card: whether it holds the decision on the plan. */
  decides?: boolean
  onPointAt: (plan: Plan, task: PlanTask) => void
  onOpenSubagent: (id: string) => void
  onOpenMockup?: (selection: MockupSelection) => void
}) {
  const t = useMessages(conversationMessages)
  const names = useSettingNames()
  const optionWords = useOptionWords()
  if (entry.kind === 'UserMessage') {
    const notice = noticeOf(entry)
    if (notice !== null) return <NoticeItem body={entry.body} card={notice.card} recheck={notice.recheck} projectId={projectId} sender={notice.sender} answerable={readOnly !== true} />
    return (
      <div className="flex justify-end">
        <div className="flex max-w-[82%] flex-col items-end gap-2">
          {entry.attachments.length > 0 && <div className="flex flex-wrap justify-end gap-2">
            {entry.attachments.map(image => (
              <ImageZoom
                key={image.id}
                src={attachmentUrl(entry.thread_id, image.id)}
                alt={image.name ?? t('attachedImage')}
                loading="lazy"
                className="max-h-48 max-w-64 rounded-lg border border-accent-line/25 object-contain"
              />
            ))}
          </div>}
          {entry.body !== '' && <div
            dir="auto"
            className="max-w-full rounded-2xl rounded-ee-md surface-glow px-4 py-3 text-start text-sm whitespace-pre-wrap text-foreground [unicode-bidi:plaintext]"
          >
            <p>{entry.body}</p>
          </div>}
          <PassedFrom card={entry.card} />
        </div>
      </div>
    )
  }
  if (entry.kind === 'AgentMessage') {
    return (
      <>
        <ReplyText text={entry.body} />
        {wasCut(entry) && <p className="flex items-start gap-2 text-xs text-muted-foreground">
          <Scissors aria-hidden className="mt-0.5 size-3.5 shrink-0 text-warning" />
          <span>{t('cutHere')}</span>
        </p>}
      </>
    )
  }
  if (entry.kind === 'DesignSessionOffer') {
    return readOnly ? <p>{t('uiuxSession')}</p> : <DesignSessionCard projectId={projectId} entry={entry} />
  }
  if (entry.kind === 'DesignSessionMessage') return <DesignSessionMessage projectId={projectId} entry={entry} />
  if (entry.kind === 'DesignHandoff') return <HandoffCard projectId={projectId} entry={entry} readOnly={readOnly} />
  if (entry.kind === 'DesignTargetSuggestion') {
    return readOnly ? <p dir="auto">{entry.body}</p> : <DesignTargetSuggestion entry={entry} projectId={projectId} />
  }
  if (entry.kind === 'MockupSaved') {
    const { mockup_id, revision, screen_id } = entry.card ?? {}
    if (typeof mockup_id !== 'string' || typeof revision !== 'number') return <p>{t('mockupSaved')}</p>
    const selection = { mockup_id, revision }
    return (
      <div className="surface-panel flex flex-wrap items-center gap-3 rounded-xl p-3 text-sm">
        <span>{typeof screen_id === 'string' ? `${screen_id} · ` : ''}{t('mockupSaved')}</span>
        {onOpenMockup && !readOnly ? (
          <Button size="sm" variant="outline" onClick={() => onOpenMockup(selection)}>{t('openMockup', { revision })}</Button>
        ) : (
          <Link to="/projects/$projectId/state" params={{ projectId }} search={{ view: 'mockups', ...selection }}
            className="text-primary underline">{t('openMockup', { revision })}</Link>
        )}
      </div>
    )
  }
  if (readOnly && (entry.kind === 'PersonQuestion' || entry.kind === 'PermissionAsked' ||
    entry.kind === 'VisionProposal' || entry.kind === 'MapProposal' ||
    entry.kind === 'RoadmapProposal' || entry.kind === 'DecisionProposal')) {
    return <p dir="auto" className="whitespace-pre-wrap text-sm text-muted-foreground">{entry.body}</p>
  }
  if (entry.kind === 'PersonQuestion') return <PersonQuestionCard entry={entry} />
  if (entry.kind === 'ProjectChange') return <ProjectChangeLine entry={entry} readOnly={readOnly} />
  if (entry.kind === 'PermissionAsked') {
    return <PermissionCard entry={entry} projectId={projectId} />
  }
  if (entry.kind === 'PermissionAnswered') {
    return (
      <p
        className={cn('inline-flex items-center gap-2 rounded-lg border px-3 py-1.5 text-xs',
          saidNo(entry) ? 'border-border bg-muted text-foreground' : 'border-success/25 bg-success/10 text-success')}
      >
        <bdi>{optionWords(entry.body)?.text ?? entry.body}</bdi> · {t('byYou')}
      </p>
    )
  }
  if (entry.kind === 'PermissionRefused' && typeof entry.card?.reason === 'string') {
    return (
      <p
        className="rounded-xl border border-warning/25 bg-warning/10 px-3.5 py-2.5 text-xs text-warning"
      >
        <span dir="auto">{entry.body}</span> · {entry.card.reason}
      </p>
    )
  }
  if (entry.kind === 'VisionProposal') {
    return <VisionProposalCard entry={entry} projectId={projectId} />
  }
  if (entry.kind === 'MapProposal') return <MapProposalCard entry={entry} projectId={projectId} />
  if (entry.kind === 'RoadmapProposal') {
    return <RoadmapProposalCard entry={entry} projectId={projectId} />
  }
  if (entry.kind === 'DecisionProposal') return <DecisionProposalCard entry={entry} projectId={projectId} />
  if (entry.kind === 'Subagent') {
    const card = subagentOf(entry)
    return card === null ? null : <SubagentCardView card={card} onOpen={onOpenSubagent} />
  }
  if (entry.kind === 'TodoList') {
    const list = readTodoList(entry.card)
    if (list !== null) return <TodoCard items={list.entries} />
  }
  if (entry.kind === 'PlanView') {
    return <PlanCard entry={entry} projectId={projectId} decides={decides} onPointAt={onPointAt} />
  }
  if (entry.kind === 'PlanApproved') {
    return (
      <p className="inline-flex items-center gap-2 rounded-lg border border-success/25 bg-success/10 px-3 py-1.5 text-xs text-success">
        <CircleCheck aria-hidden className="size-3.5 shrink-0" />
        <PlanApprovedLine entry={entry} />
      </p>
    )
  }
  if (entry.kind === 'PermissionRefused') {
    // Refused in the mode the turn ran in; only a mode that asks refuses,
    // so without a record it is the initial mode. The unattended mode
    // does not ask.
    const refusedIn = requestedMode ?? policy.initial_mode
    return (
      <p className="flex items-start gap-2 rounded-xl border border-warning/25 bg-warning/10 px-3.5 py-2.5 text-xs text-warning">
        <ShieldX aria-label={t('permissionRefused')} className="mt-px size-3.5 shrink-0" />
        <span>
          <code dir="ltr" className="font-mono break-all whitespace-pre-wrap">{entry.body}</code>
          {refusedIn !== null && <> — {t('refusedIn', { mode: names.name('mode', refusedIn, modeLabel(policy, refusedIn)) })}</>}
          {policy.unattended_mode !== null && refusedIn !== policy.unattended_mode && (
            <>. {t('wouldAllow', { mode: names.name('mode', policy.unattended_mode, modeLabel(policy, policy.unattended_mode)) })}</>
          )}
        </span>
      </p>
    )
  }
  return (
    <p dir="auto" className="text-xs text-faint-foreground">
      {entry.body}
    </p>
  )
}
