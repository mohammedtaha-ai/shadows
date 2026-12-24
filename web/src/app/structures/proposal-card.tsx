// One job: the structure the Planner proposes, in its conversation: its picture, what breaks it, and
// the person's yes or no.
import { useQuery } from '@tanstack/react-query'
import { answerStructureProposal, structureKeys, structureProposalQuery } from '@/api/structures'
import { Button } from '@/components/ui/button'
import { panelVariants } from '@/components/ui/panel'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { layerName } from './layout'
import { StructurePicture } from './picture'
import { useCommand } from './use-command'

export function StructureProposalCard({ projectId, proposalId, fallback }: { projectId: string; proposalId: string; fallback: string }) {
  const query = useQuery(structureProposalQuery(projectId, proposalId))
  const answer = useCommand((command_id, value: { answer: 'approve' | 'decline' }) =>
    answerStructureProposal(projectId, proposalId, value.answer, command_id), structureKeys.project(projectId))
  const proposal = query.data
  return <article data-structure-proposal={proposalId} className={panelVariants({ className: 'space-y-3' })}>
    {!proposal ? <>
      {fallback !== '' && <p dir="auto">{fallback}</p>}
      {query.isPending && <SkeletonContent label="Loading the proposed structure…" />}
      {query.error && <ErrorLine error={query.error} />}
    </> : <>
      <header>
        <p className="text-xs text-muted-foreground">Proposed structure</p>
        <h3 dir="auto" className="font-semibold text-foreground">{proposal.name}</h3>
        <p dir="auto" className="text-sm text-muted-foreground">{proposal.about}</p>
      </header>
      <StructurePicture content={proposal.content} label={`${proposal.name} picture`} />
      {proposal.breaks && <section aria-label="What breaks it" className="space-y-1.5 text-sm">
        <h4 className="font-medium">{proposal.breaks.length === 0 ? 'Nothing in the code breaks it' : `${proposal.breaks.length} ${proposal.breaks.length === 1 ? 'place breaks' : 'places break'} it`}</h4>
        <ul className="max-h-56 space-y-1.5 overflow-y-auto">{proposal.breaks.map(item => <li key={`${item.path}:${item.line}:${item.imports}`} className="rounded-lg border border-border bg-background/60 px-3 py-2">
          <p className="break-all font-mono text-xs"><bdi dir="auto">{item.path}</bdi>:{item.line}</p>
          <p className="text-xs text-muted-foreground"><bdi>{layerName(`${item.from.part}.${item.from.layer}`)}</bdi> uses <bdi className="text-warning">{layerName(`${item.to.part}.${item.to.layer}`)}</bdi></p>
        </li>)}</ul>
      </section>}
      {proposal.status === 'Pending' ? <div className="flex gap-2">
        <Button size="sm" disabled={answer.isPending} onClick={() => answer.mutate({ answer: 'approve' })}>Approve</Button>
        <Button size="sm" variant="outline" disabled={answer.isPending} onClick={() => answer.mutate({ answer: 'decline' })}>Decline</Button>
      </div> : <p role="status" className="text-sm font-medium">{proposal.status}</p>}
      {answer.error && <ErrorLine error={answer.error} />}
    </>}
  </article>
}
