import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link, useLocation, useParams } from '@tanstack/react-router'
import { useEffect, useRef, useState } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import {
  acceptDecision, approveMapProposal, approveRoadmapProposal, approveVisionProposal,
  declineDecision, declineMapProposal, declineRoadmapProposal, declineVisionProposal,
  designKeys, waitingQuery, type WaitingItem,
} from '@/api/design'
import { ApiError } from '@/api/error'
import { useProjectEvents } from '@/stream'
import { ErrorLine } from '../error-line'
import { adrift } from '../focus-return'
import { ReadLine } from '../read-line'
import { AnsweredList } from './answered-list'
import { WaitingCard } from './waiting-card'
import { kindLabels, waitingIdentity, type Say } from './waiting-item'
import { useMessages } from '@/i18n'
import { designMessages } from '../design-messages'

type Answer = 'accept' | 'decline'

async function answerItem(projectId: string, item: WaitingItem, answer: Answer, commandId: string) {
  switch (item.kind) {
    case 'decision':
      await (answer === 'accept' ? acceptDecision : declineDecision)(projectId, item.id, item.version, commandId)
      break
    case 'vision':
      await (answer === 'accept' ? approveVisionProposal : declineVisionProposal)(projectId, item.id, commandId)
      break
    case 'map':
      await (answer === 'accept' ? approveMapProposal : declineMapProposal)(projectId, item.id, commandId)
      break
    case 'roadmap':
      await (answer === 'accept' ? approveRoadmapProposal : declineRoadmapProposal)(projectId, item.id, commandId)
      break
  }
}

function nextKinds(items: WaitingItem[], active: WaitingItem, t: Say) {
  return (Object.keys(kindLabels) as WaitingItem['kind'][]).flatMap(kind => {
    const count = items.filter(item => item !== active && item.kind === kind).length
    return count ? [`${count} ${t(kindLabels[kind][count === 1 ? 0 : 1])}`] : []
  }).join(', ')
}

export function WaitingPage() {
  const { projectId } = useParams({ from: '/projects/$projectId/waiting' })
  const asked = useLocation({ select: location => location.hash })
  return <ProjectWaiting key={`${projectId}#${asked}`} projectId={projectId} asked={asked} />
}

function ProjectWaiting({ projectId, asked }: {
  projectId: string
  /** The proposal the address names: it opens first, while it still waits. */
  asked: string
}) {
  const t = useMessages(designMessages)
  useProjectEvents(projectId)
  const client = useQueryClient()
  const query = useQuery(waitingQuery(projectId))
  const items = query.data?.items ?? []
  const [selected, setSelected] = useState<{ key: string; index: number }>()
  const selectedIndex = items.findIndex(item => selected === undefined ? item.id === asked : waitingIdentity(item) === selected.key)
  const index = selectedIndex < 0 ? (selected?.index ?? 0) % Math.max(items.length, 1) : selectedIndex
  /** The proposal being declined: it stays until its reason has reached the conversation. */
  const [held, setHeld] = useState<WaitingItem | null>(null)
  const heldNow = held && items.find(item => waitingIdentity(item) === waitingIdentity(held))
  const current = heldNow ?? held ?? items[index]
  const waits = held === null || heldNow !== undefined
  const attempt = useRef<Attempt | null>(null)
  const respond = useMutation({
    mutationFn: ({ item, answer, commandId }: { item: WaitingItem; answer: Answer; commandId: string }) =>
      answerItem(projectId, item, answer, commandId),
    onSuccess: () => { attempt.current = null },
    onSettled: () => client.invalidateQueries({ queryKey: designKeys.all(projectId) }),
  })
  const select = (item: WaitingItem, position: number) => setSelected({ key: waitingIdentity(item), index: position })
  const submit = (answer: Answer) => {
    if (!current || respond.isPending) return Promise.resolve(false)
    select(current, index)
    attempt.current = attemptFor(attempt.current, { projectId, item: waitingIdentity(current), answer })
    return respond.mutateAsync({ item: current, answer, commandId: attempt.current.commandId }).then(() => true, () => false)
  }
  const place = useRef<HTMLDivElement>(null)
  const shown = current && waitingIdentity(current)
  const answered = useRef<string | undefined>(undefined)
  // The answered card took the pressed button with it: the keyboard goes to the next one.
  useEffect(() => {
    if (answered.current === undefined || answered.current === shown) return
    answered.current = undefined
    if (adrift()) place.current?.focus()
  }, [shown])
  const error = respond.error
  const stale = error instanceof ApiError && error.problem.kind === 'daemon' && error.problem.code === 'DECISION_STALE'
  const next = current ? nextKinds(items, current, t) : ''
  return <div className="flex-1 overflow-y-auto bg-background p-6">
    <div className="mx-auto max-w-3xl space-y-5">
      <header className="flex flex-wrap items-baseline justify-between gap-2">
        <h1 className="text-xl font-semibold">{t('waitingForYou')}</h1>
        {current && waits && <p aria-live="polite" className="text-sm text-muted-foreground">{t('position', { index: index + 1, total: items.length })}</p>}
      </header>
      {query.isPending && <p role="status">{t('loadingProposals')}</p>}
      <ReadLine read={query} unread={t('proposalsUnread')} />
      {stale ? <p role="alert" className="text-sm text-destructive-foreground">{t('decisionChanged')}</p>
        : error && <ErrorLine error={error} />}
      <div ref={place} tabIndex={-1} className="outline-none">
        {current && <WaitingCard key={shown} item={current} projectId={projectId} waits={waits} busy={respond.isPending}
          onAccept={() => {
            answered.current = shown
            void submit('accept')
          }}
          onDecline={() => {
            answered.current = shown
            setHeld(current)
            return submit('decline')
          }}
          onDeclined={() => setHeld(null)}
          onSkip={() => {
            setHeld(null)
            respond.reset()
            if (items.length === 0) return
            const position = (index + (waits ? 1 : 0)) % items.length
            select(items[position], position)
          }} />}
      </div>
      {next && <p className="text-sm text-muted-foreground">{t('nextKinds', { kinds: next })}</p>}
      {query.data && !current && <div className="space-y-2">
        <p>{t('nothingWaiting')}</p>
        <Link className="text-sm underline" to="/projects/$projectId/workspace" params={{ projectId }}>{t('openWorkspace')}</Link>
      </div>}
      {query.data && <AnsweredList answered={query.data.answered} projectId={projectId} />}
    </div>
  </div>
}
