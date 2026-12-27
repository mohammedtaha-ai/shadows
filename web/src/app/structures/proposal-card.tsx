// One job: the structure the Planner proposes, in its conversation: its picture, what breaks it, and
// the person's yes or no.
import { Rich, tr, word } from '@/i18n'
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
      {query.isPending && <SkeletonContent label={tr('structures.loadingTheProposedStructure')} />}
      {query.error && <ErrorLine error={query.error} />}
    </> : <>
      <header>
        <p className="text-xs text-muted-foreground">{tr('structures.proposedStructure')}</p>
        <h3 dir="auto" className="font-semibold text-foreground">{proposal.name}</h3>
        <p dir="auto" className="text-sm text-muted-foreground">{proposal.about}</p>
      </header>
      <StructurePicture content={proposal.content} label={tr('structures.picture', { proposal: proposal.name })} />
      {proposal.breaks && <section aria-label={tr('structures.whatBreaksIt')} className="space-y-1.5 text-sm">
        <h4 className="font-medium">{proposal.breaks.length === 0 ? tr('structures.nothingInTheCodeBreaksIt') : tr('structures.placesBreakIt', { count: proposal.breaks.length })}</h4>
        <ul className="max-h-56 space-y-1.5 overflow-y-auto">{proposal.breaks.map(item => <li key={`${item.path}:${item.line}:${item.imports}`} className="rounded-lg border border-border bg-background/60 px-3 py-2">
          <p className="break-all font-mono text-xs"><bdi dir="auto">{item.path}</bdi>:{item.line}</p>
          <p className="text-xs text-muted-foreground"><Rich text="structures.uses" values={{ layerName: layerName(`${item.from.part}.${item.from.layer}`), layerName2: layerName(`${item.to.part}.${item.to.layer}`) }} parts={{ bdi: <bdi />, bdi2: <bdi className="text-warning" /> }} /></p>
        </li>)}</ul>
      </section>}
      {proposal.status === 'Pending' ? <div className="flex gap-2">
        <Button size="sm" disabled={answer.isPending} onClick={() => answer.mutate({ answer: 'approve' })}>{tr('structures.approve')}</Button>
        <Button size="sm" variant="outline" disabled={answer.isPending} onClick={() => answer.mutate({ answer: 'decline' })}>{tr('structures.decline')}</Button>
      </div> : <p role="status" className="text-sm font-medium">{word(proposal.status)}</p>}
      {answer.error && <ErrorLine error={answer.error} />}
    </>}
  </article>
}
