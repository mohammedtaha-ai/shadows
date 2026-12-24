import type { Operation } from '@/api/threads'
import { useMessages } from '@/i18n'
import { conversationMessages } from './conversation-messages'

export type PlanningContextState = NonNullable<NonNullable<Operation['invocation']>['planning_context']>

export function ContextState({ state }: { state: PlanningContextState }) {
  const t = useMessages(conversationMessages)
  return <>{state === 'heard' ? t('heard') : t('notConfirmed')}</>
}

export function ContextMark({ state, onOpen }: { state: PlanningContextState; onOpen: () => void }) {
  const t = useMessages(conversationMessages)
  return <button type="button" onClick={onOpen}
    className="rounded-md border border-border/70 px-2 py-1 text-xs text-muted-foreground hover:bg-muted hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring">
    {t('planningContext')} · <ContextState state={state} />
  </button>
}
