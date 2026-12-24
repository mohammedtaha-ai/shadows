// One job: every decision of the project, the ones still open first.
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { cn } from 'cn'
import { decisionsQuery, type DecisionRecord } from '@/api/design'
import { ReplyText } from '@/app/conversation'
import { SkeletonContent } from '@/components/ui/skeleton'
import { Nothing } from '../home/section'
import { ErrorLine } from '../error-line'
import { directionOf } from '../text-direction'

const LOOKS: Record<DecisionRecord['state'], { label: string; className: string }> = {
  proposed: { label: 'Waits for you', className: 'bg-warning/15 text-warning' },
  accepted: { label: 'Accepted', className: 'bg-success/15 text-success' },
  declined: { label: 'Declined', className: 'bg-destructive/15 text-destructive-foreground' },
  superseded: { label: 'Replaced', className: 'bg-muted text-muted-foreground' },
}
const ORDER: DecisionRecord['state'][] = ['proposed', 'accepted', 'declined', 'superseded']

export function DecisionsView({ projectId }: { projectId: string }) {
  const decisions = useQuery(decisionsQuery(projectId))
  if (decisions.error !== null) return <ErrorLine error={decisions.error} />
  if (decisions.data === undefined) return <SkeletonContent label="Reading the decisions…" />
  if (decisions.data.length === 0) return <Nothing>
    No decision yet. When a choice of technology or rule comes up, the Planner proposes it here with its reason.
  </Nothing>
  const sorted = [...decisions.data].sort((a, b) => ORDER.indexOf(a.state) - ORDER.indexOf(b.state) || b.created_at.localeCompare(a.created_at))
  return (
    <ul className="space-y-3">
      {sorted.map(decision => {
        const { label, className } = LOOKS[decision.state]
        return (
          <li key={`${decision.id}:${decision.version}`} dir={directionOf(decision.title)} className={cn('space-y-2 rounded-xl border border-border bg-card p-4', decision.state === 'superseded' && 'opacity-70')}>
            <div className="flex items-start gap-3">
              <span className="mt-0.5 font-mono text-xs text-muted-foreground">{decision.id}</span>
              <h2 dir="auto" className="min-w-0 flex-1 text-start text-sm font-semibold">{decision.title}</h2>
              <span className={cn('shrink-0 rounded-full px-2 py-0.5 text-2xs font-semibold', className)}>{label}</span>
            </div>
            <div className="text-sm"><ReplyText text={decision.decision} /></div>
            {decision.rationale !== '' && <details className="text-sm text-muted-foreground">
              <summary className="cursor-pointer text-xs font-medium hover:text-foreground">Why</summary>
              <div className="pt-1.5"><ReplyText text={decision.rationale} /></div>
            </details>}
            {decision.state === 'proposed' && <Link to="/projects/$projectId/waiting" params={{ projectId }} className="inline-block text-xs font-medium text-accent-line hover:underline">Answer it</Link>}
          </li>
        )
      })}
    </ul>
  )
}
