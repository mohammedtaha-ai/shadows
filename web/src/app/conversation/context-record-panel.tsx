import { Rich, tr } from '@/i18n'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useQuery } from '@tanstack/react-query'
import { carriedContextQuery } from '@/api/planning-context'
import { ErrorLine } from '../error-line'
import { ContextState, type PlanningContextState } from './context-mark'

export function ContextRecordPanel({ operationId, state }: {
  operationId: string
  state: PlanningContextState
}) {
  const record = useQuery(carriedContextQuery(operationId))
  const carried = record.data?.carried
  return <section aria-label={tr('conversation.planningContextBesideTheConversation')} className="flex min-h-0 flex-1 flex-col">
    <header className="border-b border-border/70 px-4 py-3">
      <div>
        <h2 className="text-sm font-semibold">{tr('conversation.planningContext')}</h2>
        <p role="status" className="mt-0.5 text-xs text-muted-foreground"><ContextState state={state} /></p>
      </div>
    </header>
    <div className="min-h-0 flex-1 space-y-4 overflow-y-auto px-4 py-3 text-xs">
      {record.isPending && <SkeletonContent label={tr('conversation.readingPlanningContext')} layout="detail" />}
      {record.error !== null && <ErrorLine error={record.error} />}
      {record.data === null && <p>{tr('conversation.noPlanningContextRecordIsAvailableFor')}</p>}
      {carried !== undefined && <>
        <dl className="grid grid-cols-[1fr_auto] gap-x-3 gap-y-1 tabular-nums">
          <dt>{tr('conversation.indexTokens')}</dt><dd>{carried.index_tokens}</dd>
          <dt>{tr('conversation.detailTokens')}</dt><dd>{carried.detail_tokens}</dd>
          <dt>{tr('conversation.overBudgetTokens')}</dt><dd>{carried.over_tokens}</dd>
        </dl>
        {carried.cuts.length > 0 && <section>
          <h3 className="mb-1 font-semibold">{tr('conversation.cuts')}</h3>
          <ul className="space-y-1 text-muted-foreground">
            {carried.cuts.map((cut, index) => <li key={index} dir="auto">{cut}</li>)}
          </ul>
        </section>}
        {carried.sources.length > 0 && <section>
          <h3 className="mb-1 font-semibold">{tr('conversation.sources')}</h3>
          <ul className="space-y-1 break-words text-muted-foreground">
            {carried.sources.map(({ kind, id, version }, index) =>
              <li key={index}><Rich text="conversation.version2" values={{ kind, id, version }} parts={{ bdi: <bdi />, bdi2: <bdi /> }} /></li>)}
          </ul>
        </section>}
        <section>
          <h3 className="mb-1 font-semibold">{tr('conversation.recordedText')}</h3>
          <pre dir="auto" className="rounded-lg border border-border/60 bg-background/60 p-3 text-start leading-relaxed whitespace-pre-wrap [overflow-wrap:anywhere]">
            {carried.text}
          </pre>
        </section>
      </>}
    </div>
  </section>
}
