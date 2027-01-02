import { Rich, tr, said } from '@/i18n'
import { Quotable, QuotedText } from '@/app/quote'
import { MarkedPages, pagePictures, readMarked } from '@/app/page-marks'
import { HandoffCard } from '../design-handoff'
import { DesignTargetSuggestion } from './design-target-suggestion'
// One job: how one durable thread entry reads in the conversation — a
// message, a subagent's card, a plan card, or a system line. Tool calls are
// drawn as groups by `ToolGroup`.

import { CircleCheck, ShieldX } from 'lucide-react'
import { Suspense, lazy } from 'react'
import { Link } from '@tanstack/react-router'
import type { MockupSelection } from '@/api/mockups'
import { type Plan, type PlanTask } from '@/api/workflows'
import { attachmentUrl, type ThreadEntry } from '@/api/threads'
import { readTodoList } from '@/stream'
import { type HarnessPolicy, modeLabel } from '@/api/harnesses'
import { ImageZoom } from './image-zoom'
import { PlanCard } from './plan-card'
import { SubagentCardView } from './subagent-card'
import { StructureProposalCard } from '@/app/structures/proposal-card'
import { MapProposalCard, RoadmapProposalCard, VisionProposalCard } from '@/app/design'
import { DecisionProposalCard } from './decision-proposal-card'
import { TodoCard } from './todo-card'
import { NoticeItem, ProjectChangeLine } from './notice-item'
import { noticeOf, subagentOf } from './tool-text'
import { PermissionCard } from './permission-card'
import { SpokenWords } from './spoken-words'
import { PersonQuestionCard } from './person-question-card'
import { DesignSessionCard, DesignSessionMessage } from './design-session-card'
import { Button } from '@/components/ui/button'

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
  onPointAt: (plan: Plan, task: PlanTask) => void
  onOpenSubagent: (id: string) => void
  onOpenMockup?: (selection: MockupSelection) => void
}) {
  if (entry.kind === 'UserMessage') {
    const notice = noticeOf(entry)
    if (notice !== null) return <NoticeItem body={entry.body} card={notice.card} recheck={notice.recheck} intake={notice.intake} merged={notice.merged} projectId={projectId} sender={notice.sender} />
    const marked = readMarked(entry.body)
    const { own, ofPages } = pagePictures(entry.attachments, marked?.pages.length ?? 0)
    const words = marked === null ? entry.body : marked.words
    return (
      <div className="flex justify-end">
        <div className="flex max-w-[82%] min-w-0 flex-col items-end gap-2">
          {own.length > 0 && <div className="flex flex-wrap justify-end gap-2">
            {own.map(image => (
              <ImageZoom
                key={image.id}
                src={attachmentUrl(entry.thread_id, image.id)}
                alt={image.name ?? tr('conversation.attachedImage')}
                loading="lazy"
                className="max-h-48 max-w-64 rounded-lg border border-accent-line/25 object-contain"
              />
            ))}
          </div>}
          {words !== '' && <div
            dir="auto"
            className="max-w-full rounded-2xl rounded-ee-md surface-glow px-4 py-3 text-start text-sm whitespace-pre-wrap text-foreground [unicode-bidi:plaintext]"
          >
            <QuotedText text={words} />
          </div>}
          {marked !== null && <MarkedPages pages={marked.pages} pictures={ofPages?.map(image => attachmentUrl(entry.thread_id, image.id)) ?? null} />}
        </div>
      </div>
    )
  }
  if (entry.kind === 'AgentMessage') return readOnly ? <ReplyText text={entry.body} /> : <Quotable><ReplyText text={entry.body} /></Quotable>
  if (entry.kind === 'Spoken') return <SpokenWords entry={entry} />
  if (entry.kind === 'DesignSessionOffer') {
    return readOnly ? <p>{entry.body}</p> : <DesignSessionCard projectId={projectId} entry={entry} />
  }
  if (entry.kind === 'DesignSessionMessage') return <DesignSessionMessage projectId={projectId} entry={entry} />
  if (entry.kind === 'DesignHandoff') return <HandoffCard projectId={projectId} entry={entry} readOnly={readOnly} />
  if (entry.kind === 'DesignTargetSuggestion') {
    return readOnly ? <p dir="auto">{entry.body}</p> : <DesignTargetSuggestion entry={entry} projectId={projectId} />
  }
  if (entry.kind === 'MockupSaved') {
    const { mockup_id, revision, screen_id } = entry.card ?? {}
    if (typeof mockup_id !== 'string' || typeof revision !== 'number') return <p>{entry.body}</p>
    const selection = { mockup_id, revision }
    return (
      <div className="surface-panel flex flex-wrap items-center gap-3 rounded-xl p-3 text-sm">
        <span>{typeof screen_id === 'string' ? `${screen_id} · ` : ''}{tr('conversation.mockupSaved')}</span>
        {onOpenMockup && !readOnly ? (
          <Button size="sm" variant="outline" onClick={() => onOpenMockup(selection)}>{tr('conversation.openMockupV', { revision })}</Button>
        ) : (
          <Link to="/projects/$projectId/state" params={{ projectId }} search={{ view: 'mockups', ...selection }}
            className="text-primary underline">{tr('conversation.openMockupV', { revision })}</Link>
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
  if (entry.kind === 'ProjectChange') return <ProjectChangeLine entry={entry} />
  if (entry.kind === 'WentOn') {
    return (
      <p className="text-xs text-faint-foreground">
        {tr('conversation.wentOn')} · <bdi>{entry.body}</bdi>
      </p>
    )
  }
  if (entry.kind === 'PermissionAsked') {
    return <PermissionCard entry={entry} projectId={projectId} />
  }
  if (entry.kind === 'PermissionAnswered') {
    return (
      <p
        className="inline-flex items-center gap-2 rounded-lg border border-success/25 bg-success/10 px-3 py-1.5 text-xs text-success"
      >
        <Rich text="conversation.byYou" values={{ body: entry.body }} parts={{ span: <span dir="auto" /> }} />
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
  // Not yet one of the served entry kinds.
  if (entry.kind === 'StructureProposal' && typeof entry.card?.id === 'string') {
    return <StructureProposalCard projectId={projectId} proposalId={entry.card.id} fallback={entry.body ?? ''} />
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
    return <PlanCard entry={entry} projectId={projectId} onPointAt={onPointAt} />
  }
  if (entry.kind === 'PlanApproved') {
    return (
      <p className="inline-flex items-center gap-2 rounded-lg border border-success/25 bg-success/10 px-3 py-1.5 text-xs text-success">
        <CircleCheck aria-hidden className="size-3.5 shrink-0" />
        <span dir="auto">{said(entry.body)}</span>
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
        <ShieldX aria-label={tr('conversation.permissionRefused')} className="mt-px size-3.5 shrink-0" />
        <span>
          <code className="font-mono break-all whitespace-pre-wrap">{entry.body}</code>
          {refusedIn !== null && <> {tr('conversation.refusedIn', { policy: modeLabel(policy, refusedIn) })}</>}
          {policy.unattended_mode !== null && refusedIn !== policy.unattended_mode && (
            <>{tr('conversation.wouldAllowIt', { policy: modeLabel(policy, policy.unattended_mode) })}</>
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
