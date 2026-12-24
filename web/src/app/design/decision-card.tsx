import type { ReactNode } from 'react'
import type { DecisionRecord } from '@/api/design'
import { useMessages } from '@/i18n'
import { panelVariants } from '@/components/ui/panel'
import { designMessages } from '../design-messages'

export function DecisionCard({ decision, actions }: { decision: DecisionRecord; actions: ReactNode }) {
  const t = useMessages(designMessages)
  return <article className={panelVariants({ className: 'space-y-3' })}>
    <h3 dir="auto" className="font-semibold">{decision.title}</h3>
    <p dir="auto" className="whitespace-pre-wrap text-sm">{decision.decision}</p>
    <p dir="auto" className="whitespace-pre-wrap text-sm text-muted-foreground">{decision.rationale}</p>
    {decision.source && <p dir="auto" className="text-xs text-muted-foreground">{t('source', { source: decision.source })}</p>}
    {actions}
  </article>
}
