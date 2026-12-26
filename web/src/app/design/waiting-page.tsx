import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link, useParams } from '@tanstack/react-router'
import { useRef, useState } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import {
  acceptDecision, approveMapProposal, approveRoadmapProposal, approveVisionProposal,
  declineDecision, declineMapProposal, declineRoadmapProposal, declineVisionProposal,
  designKeys, waitingQuery, type WaitingProposal,
} from '@/api/design'
import { ApiError } from '@/api/error'
import { useProjectEvents } from '@/stream'
import { ErrorLine } from '../error-line'
import { exceptionsQuery } from '@/api/structures'
import { ExceptionRequest } from '@/app/structures/exception-request'
import { projectsQuery } from '@/api/projects'
import { workKey } from '../home/feed'
import { WorkRow } from '../home/rows'
import { Rows, Section } from '../home/section'
import { AnsweredList } from './answered-list'
import { WaitingCard } from './waiting-card'
import { isProposal, kindLabels, waitingIdentity } from './waiting-item'

type Answer = 'accept' | 'decline'

async function answerItem(projectId: string, item: WaitingProposal, answer: Answer, commandId: string) {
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

function nextKinds(items: WaitingProposal[], active: WaitingProposal) {
  return (Object.keys(kindLabels) as WaitingProposal['kind'][]).flatMap(kind => {
    const count = items.filter(item => item !== active && item.kind === kind).length
    return count ? [`${count} ${kindLabels[kind][count === 1 ? 0 : 1]}`] : []
  }).join(', ')
}

export function WaitingPage() {
  const { projectId } = useParams({ from: '/projects/$projectId/waiting' })
  return <ProjectWaiting key={projectId} projectId={projectId} />
}

function ProjectWaiting({ projectId }: { projectId: string }) {
  useProjectEvents(projectId)
  const client = useQueryClient()
  const query = useQuery(waitingQuery(projectId))
  const items = query.data?.items.filter(isProposal) ?? []
  const work = query.data?.work ?? []
  const project = useQuery(projectsQuery).data?.find(entry => entry.id === projectId)
  const exceptions = useQuery(exceptionsQuery(projectId))
  const asked = exceptions.data?.filter(item => item.state === 'asked') ?? []
  const [selected, setSelected] = useState<{ key: string; index: number }>()
  const selectedIndex = items.findIndex(item => waitingIdentity(item) === selected?.key)
  const index = selectedIndex < 0 ? (selected?.index ?? 0) % Math.max(items.length, 1) : selectedIndex
  const current = items[index]
  const attempt = useRef<Attempt | null>(null)
  const respond = useMutation({
    mutationFn: ({ item, answer, commandId }: { item: WaitingProposal; answer: Answer; commandId: string }) =>
      answerItem(projectId, item, answer, commandId),
    onSuccess: () => { attempt.current = null },
    onSettled: () => client.invalidateQueries({ queryKey: designKeys.all(projectId) }),
  })
  const select = (item: WaitingProposal, position: number) => setSelected({ key: waitingIdentity(item), index: position })
  const submit = (answer: Answer) => {
    if (!current || respond.isPending) return
    select(current, index)
    attempt.current = attemptFor(attempt.current, { projectId, item: waitingIdentity(current), answer })
    respond.mutate({ item: current, answer, commandId: attempt.current.commandId })
  }
  const error = respond.error
  const stale = error instanceof ApiError && error.problem.kind === 'daemon' && error.problem.code === 'DECISION_STALE'
  const next = current ? nextKinds(items, current) : ''
  return <div className="flex-1 overflow-y-auto bg-background p-6">
    <div className="mx-auto max-w-3xl space-y-5">
      <header className="flex flex-wrap items-baseline justify-between gap-2">
        <h1 className="text-xl font-semibold">Waiting for you</h1>
        {current && <p aria-live="polite" className="text-sm text-muted-foreground">{index + 1} of {items.length}</p>}
      </header>
      {query.isPending && <p role="status">Loading proposals…</p>}
      {query.error && <ErrorLine error={query.error} />}
      {stale ? <p role="alert" className="text-sm text-destructive-foreground">This decision changed.</p>
        : error && <ErrorLine error={error} />}
      {current && <WaitingCard item={current} projectId={projectId} busy={respond.isPending}
        onAccept={() => submit('accept')} onDecline={() => submit('decline')}
        onSkip={() => {
          const position = (index + 1) % items.length
          select(items[position], position)
          respond.reset()
        }} />}
      {next && <p className="text-sm text-muted-foreground">Next: {next}</p>}
      {asked.length > 0 && <Section title="Exceptions agents ask for" count={asked.length}>
        <Rows>{asked.map(item => <ExceptionRequest key={item.id} projectId={projectId} exception={item} />)}</Rows>
      </Section>}
      {project !== undefined && work.length > 0 && <Section title="Work that waits for you" count={work.length}>
        <Rows>{work.map(item => <WorkRow key={workKey(item)} of={{ project, item }} />)}</Rows>
      </Section>}
      {query.data && !current && asked.length === 0 && work.length === 0 && <div className="space-y-2">
        <p>Nothing is waiting for you.</p>
        <Link className="text-sm underline" to="/projects/$projectId/workspace" params={{ projectId }}>Open workspace</Link>
      </div>}
      {query.data && <AnsweredList answered={query.data.answered} projectId={projectId} />}
    </div>
  </div>
}
