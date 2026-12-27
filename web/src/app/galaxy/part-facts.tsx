// One job: what a part is, in words: what it owns, where it lives, what it serves, what it promises.
import { Rich, tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { partQuery, visionQuery } from '@/api/design'
import { plansQuery } from '@/api/workflows'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'

export function PartFacts({ projectId, partId, onEdit }: { projectId: string; partId: string; onEdit: () => void }) {
  const part = useQuery(partQuery(projectId, partId))
  const vision = useQuery(visionQuery(projectId))
  const plans = useQuery(plansQuery(projectId, true))
  const [contract, setContract] = useState(false)
  if (part.isPending) return <SkeletonContent label={tr('galaxy.loadingPart')} />
  if (part.error) return <ErrorLine error={part.error} />
  const content = part.data.part.content
  const items = Object.values(vision.data?.content ?? {}).flat()
  const layers = content.layers ?? []
  const linked = plans.data?.filter(plan => part.data.plans.includes(plan.plan_id)) ?? []
  const rules = content.contract?.rules ?? []
  return (
    <div className="space-y-4">
      {content.responsibility && <p dir="auto" className="whitespace-pre-wrap text-[13px] leading-relaxed text-foreground">{content.responsibility}</p>}
      <div className="flex flex-wrap gap-2">
        <Button size="sm" onClick={onEdit}>{tr('galaxy.edit')}</Button>
        {content.contract && <Button size="sm" variant="secondary" onClick={() => setContract(true)}>{tr('galaxy.viewContract')}</Button>}
        <Link to="/projects/$projectId/new" params={{ projectId }} search={{ anchor: `part:${partId}` }}
          className="self-center text-xs text-accent-line hover:underline">{tr('galaxy.planFromHere')}</Link>
      </div>
      {(content.folder || layers.length > 0) && (
        <Block title={tr('galaxy.whereItLives')}>
          {content.folder && <p dir="ltr" className="text-start font-mono text-xs break-all text-muted-foreground">{content.folder}</p>}
          {layers.length > 0 && <ul aria-label={tr('galaxy.layers', { content: content.title })} className="space-y-0.5 text-xs">
            {layers.map(layer => <li key={layer.layer} className="break-words"><span className="font-medium">{layer.layer}</span>
              <span className="text-faint-foreground"> · {layer.not_used != null ? tr('galaxy.notUsed', { not_used: layer.not_used }) : layer.place || tr('galaxy.placeNotRecorded')}</span></li>)}
          </ul>}
        </Block>
      )}
      {(content.serves ?? []).length > 0 && (
        <Block title={tr('galaxy.goalsItServes')}>
          <ul className="space-y-1">
            {content.serves!.map(id => {
              const text = items.find(item => item.id === id)?.text ?? tr('galaxy.removedItem')
              return <li key={id}><details className="group text-[13px]">
                <summary className="cursor-pointer list-none rounded-md px-1 py-0.5 hover:bg-accent-line/10">
                  <span dir="auto" className="block truncate group-open:whitespace-pre-wrap">{text}</span>
                </summary>
              </details></li>
            })}
          </ul>
        </Block>
      )}
      {linked.length > 0 && (
        <Block title={tr('galaxy.linkedPlans')}>
          <ul className="space-y-0.5">{linked.map(plan => <li key={plan.plan_id}>
            <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: plan.id }} dir="auto"
              className="text-[13px] text-accent-line hover:underline">{plan.title}</Link></li>)}
          </ul>
        </Block>
      )}
      {rules.length > 0 && <Block title={tr('galaxy.rules')}><ul className="font-mono text-xs text-muted-foreground">{rules.map(rule => <li key={rule}>{rule}</li>)}</ul></Block>}
      {(part.data.binding_plans?.length ?? 0) > 0 && (
        <Block title={tr('galaxy.plansAdoptingItsContracts')}>
          <ul className="space-y-0.5 text-xs">{part.data.binding_plans!.map(plan => <li key={`${plan.workflow_id}:${plan.binding.agreement_id}:${plan.binding.task}:${plan.binding.role}`}>
            <Link to="/projects/$projectId/workflows/$workflowId" params={{ projectId, workflowId: plan.workflow_id }} className="text-accent-line hover:underline"><bdi>{plan.title}</bdi></Link>
          </li>)}</ul>
        </Block>
      )}
      <Dialog open={contract} onOpenChange={setContract}>
        <DialogContent className="max-h-[80dvh] overflow-y-auto">
          <DialogTitle><Rich text="galaxy.contract" values={{ content: content.title }} parts={{ bdi: <bdi /> }} /></DialogTitle>
          <pre dir="auto" className="font-mono text-xs break-words whitespace-pre-wrap">{`${content.contract?.header ?? ''}\n${rules.join('\n')}`}</pre>
        </DialogContent>
      </Dialog>
    </div>
  )
}

function Block({ title, children }: { title: string; children: React.ReactNode }) {
  return <section className="space-y-1"><h3 className="text-xs font-semibold text-muted-foreground">{title}</h3>{children}</section>
}
