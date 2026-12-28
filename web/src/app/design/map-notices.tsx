// One job: what about the project map waits for the person: proposals, drift, missing parts.
import { Rich, tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { mapProposalsQuery, stageQuery } from '@/api/design'
import { threadsQuery } from '@/api/threads'
import { ErrorLine } from '../error-line'
import { useMapApproved } from './use-map-approved'
import { WaitingLink } from './waiting-link'

export function MapNotices({ projectId, whole }: {
  projectId: string
  /** The whole project is shown, not one part: what it lacks belongs here. */
  whole: boolean
}) {
  const approved = useMapApproved(projectId)
  const stage = useQuery(stageQuery(projectId))
  const proposals = useQuery(mapProposalsQuery(projectId))
  const threads = useQuery(threadsQuery(projectId))
  const pending = proposals.data?.filter(p => p.thread_id !== null && p.status === 'Pending' && !p.outdated) ?? []
  const counts = new Map<string, number>()
  for (const p of pending) if (p.thread_id !== null) counts.set(p.thread_id, (counts.get(p.thread_id) ?? 0) + 1)
  const card = 'pointer-events-auto rounded-xl border border-warning/40 bg-card px-3 py-2 text-xs shadow-sm'
  return (
    <>
      {!approved && !stage.isPending && !proposals.isPending && stage.error === null && proposals.error === null && (
        <p className={card}>{tr('design.theFirstMapComesFromThePlanner')}</p>
      )}
      {pending.length > 0 && (
        <aside role="status" className={card}>
          <p className="font-medium">{tr('design.mapProposalsAwaitYourApproval', { count: pending.length })}</p>
          <ul className="text-muted-foreground">{[...counts].map(([threadId, count]) => <li key={threadId}>
            <Link to="/projects/$projectId/threads/$threadId" params={{ projectId, threadId }} className="hover:text-foreground hover:underline">
              <Rich text="design.pendingFrom" values={{ title: threads.data?.find(t => t.id === threadId)?.title ?? tr('design.aConversation'), count }} parts={{ name: <bdi /> }} /></Link></li>)}</ul>
        </aside>
      )}
      <span className="pointer-events-auto empty:hidden"><WaitingLink projectId={projectId} kind="map" /></span>
      {(stage.data?.drift?.length ?? 0) > 0 && (
        <aside aria-label={tr('design.mapDrift')} className={card}>
          <p className="font-medium">{tr('design.drift')}</p>
          <ul className="max-h-24 overflow-y-auto">{stage.data?.drift?.map(d => <li key={d} dir="auto">{d}</li>)}</ul>
        </aside>
      )}
      {whole && stage.data && stage.data.map_revision > 0 && stage.data.missing.length > 0 && (
        <p role="status" className={card}><Rich text="design.theProjectsStructureAlsoAsksForA" values={{ missing: stage.data.missing.join(', ') }} parts={{ strong: <strong className="font-medium" /> }} /></p>
      )}
      {stage.error && <ErrorLine error={stage.error} />}{proposals.error && <ErrorLine error={proposals.error} />}
    </>
  )
}
