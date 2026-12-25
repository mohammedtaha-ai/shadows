// One job: every decision of the project, the ones still open first.
import { useQuery } from '@tanstack/react-query'
import { Link, useLocation } from '@tanstack/react-router'
import { cn } from 'cn'
import { useEffect } from 'react'
import { decisionsQuery, type DecisionRecord } from '@/api/design'
import { ReplyText } from '@/app/conversation'
import { SkeletonContent } from '@/components/ui/skeleton'
import { Nothing } from '../home/section'
import { ReadLine } from '../read-line'
import { directionOf } from '../text-direction'
import { useMessages } from '@/i18n'
import { designMessages } from '../design-messages'

const LOOKS = {
  proposed: { label: 'decisionWaits', className: 'bg-warning/15 text-warning' },
  accepted: { label: 'decisionAccepted', className: 'bg-success/15 text-success' },
  declined: { label: 'decisionDeclined', className: 'bg-destructive/15 text-destructive-foreground' },
  superseded: { label: 'decisionReplaced', className: 'bg-muted text-muted-foreground' },
} as const satisfies Record<DecisionRecord['state'], { label: string; className: string }>
const ORDER: DecisionRecord['state'][] = ['proposed', 'accepted', 'declined', 'superseded']

export function DecisionsView({ projectId }: { projectId: string }) {
  const t = useMessages(designMessages)
  const decisions = useQuery(decisionsQuery(projectId))
  const asked = useLocation({ select: location => location.hash })
  const here = decisions.data !== undefined
  useEffect(() => { if (here && asked !== '') document.getElementById(asked)?.scrollIntoView?.({ block: 'center' }) }, [here, asked])
  if (decisions.data === undefined) return decisions.error === null ? <SkeletonContent label={t('decisionsReading')} /> : <ReadLine read={decisions} />
  if (decisions.data.length === 0) return <><ReadLine read={decisions} /><Nothing>{t('noDecisions')}</Nothing></>
  const sorted = [...decisions.data].sort((a, b) => ORDER.indexOf(a.state) - ORDER.indexOf(b.state) || b.created_at.localeCompare(a.created_at))
  return (<>
    <ReadLine read={decisions} className="mb-3" />
    <ul className="space-y-3">
      {sorted.map(decision => {
        const { label, className } = LOOKS[decision.state]
        const id = `decision-${decision.id}-${decision.version}`
        return (
          <li key={id} id={id} dir={directionOf(decision.title)}
            className={cn('space-y-2 rounded-xl border border-border bg-card p-4', asked === id && 'border-accent-line', decision.state === 'superseded' && 'opacity-70')}>
            <div className="flex items-start gap-3">
              <span className="mt-0.5 font-mono text-xs text-muted-foreground">{decision.id}</span>
              <h2 dir="auto" className="min-w-0 flex-1 text-start text-sm font-semibold">{decision.title}</h2>
              <span className={cn('shrink-0 rounded-full px-2 py-0.5 text-2xs font-semibold', className)}>{t(label)}</span>
            </div>
            <div className="text-sm"><ReplyText text={decision.decision} /></div>
            {decision.rationale !== '' && <details className="text-sm text-muted-foreground">
              <summary className="cursor-pointer text-xs font-medium hover:text-foreground">{t('decisionWhy')}</summary>
              <div className="pt-1.5"><ReplyText text={decision.rationale} /></div>
            </details>}
            {decision.state === 'proposed' && <Link to="/projects/$projectId/waiting" params={{ projectId }} className="inline-block text-xs font-medium text-accent-line hover:underline">{t('answerDecision')}</Link>}
          </li>
        )
      })}
    </ul>
  </>)
}
