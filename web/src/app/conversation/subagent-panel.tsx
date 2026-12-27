
import { tr } from '@/i18n'
import { Bot, Wrench } from 'lucide-react'
import type { SubagentCard } from '@/stream'
import { ReplyText } from './entry'
import { modelName, numbers } from './subagent-text'

export function SubagentPanel({ card }: { card: SubagentCard }) {
  const said = numbers(card)
  return (
    <section aria-label={tr('conversation.subagentBesideTheConversation')} className="flex min-h-0 flex-1 flex-col">
      <header className="flex items-start justify-between gap-3 border-b border-border/70 px-5 py-3.5">
        <div className="flex min-w-0 items-start gap-2.5">
          <span className="mt-0.5 flex size-7 shrink-0 items-center justify-center rounded-lg border border-accent-line/40 bg-accent/25 text-accent-line">
            <Bot aria-hidden className="size-4" />
          </span>
          <div className="min-w-0">
            <h2 dir="auto" className="text-start text-sm font-semibold text-foreground">
              {card.title || tr('conversation.subagent')}
            </h2>
            <p className="mt-0.5 font-mono text-xs text-muted-foreground">
              {[card.agentType, card.model === null ? null : modelName(card.model), card.status, said]
                .filter((part) => part !== null && part !== '')
                .join(' · ')}
            </p>
          </div>
        </div>
      </header>
      <div className="min-h-0 flex-1 space-y-5 overflow-y-auto px-5 py-4">
        {card.prompt !== null && (
          <section aria-label={tr('conversation.asked')} className="surface-panel rounded-xl p-3.5">
            <h3 className="mb-1.5 text-xs font-semibold tracking-wide text-accent-line">{tr('conversation.asked')}</h3>
            <p
              dir="auto"
              className="rounded-lg border border-border/60 bg-background/70 px-3 py-2.5 text-start text-xs leading-relaxed whitespace-pre-wrap text-foreground/90 [unicode-bidi:plaintext]"
            >
              {card.prompt}
            </p>
          </section>
        )}
        <section aria-label={tr('conversation.steps')} className="surface-panel rounded-xl p-3.5">
          <h3 className="mb-2 text-xs font-semibold tracking-wide text-accent-line">{tr('conversation.steps')}</h3>
          {card.steps.length === 0 ? (
            <p className="text-xs text-faint-foreground">
              {card.status === 'running' ? tr('conversation.noStepHasEndedYet') : tr('conversation.noSteps')}
            </p>
          ) : (
            <ol className="space-y-1.5">
              {card.steps.map((step, i) => (
                <li
                  key={i}
                  className="flex items-start gap-2.5 rounded-lg border border-border/40 bg-background/50 px-2.5 py-1.5 text-xs text-muted-foreground"
                >
                  <Wrench aria-hidden className="mt-0.5 size-3.5 shrink-0 text-accent-line" />
                  <code
                    dir="auto"
                    className="font-mono text-foreground/90 break-all whitespace-pre-wrap"
                  >
                    {step}
                  </code>
                </li>
              ))}
            </ol>
          )}
        </section>
        {card.report !== null && (
          <section aria-label={tr('conversation.report')} className="surface-panel rounded-xl p-3.5">
            <h3 className="mb-2 text-xs font-semibold tracking-wide text-accent-line">{tr('conversation.report')}</h3>
            <ReplyText text={card.report} />
          </section>
        )}
      </div>
    </section>
  )
}
