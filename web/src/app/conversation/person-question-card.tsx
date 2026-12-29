// One job: a question the Planner asked the person, as the conversation keeps it: the chosen option,
// or the options it offered. One that still waits is asked beside the message box (question-dock.tsx).

import { tr } from '@/i18n'
import { readQuestionCard } from '@/api/questions'
import type { ThreadEntry } from '@/api/threads'

export function PersonQuestionCard({ entry }: { entry: ThreadEntry }) {
  const card = readQuestionCard(entry.card)
  if (card === null) {
    return <p dir="auto" className="text-xs text-faint-foreground">{entry.body}</p>
  }
  return (
    <section aria-label={tr('conversation.question')} className="space-y-1.5 rounded-lg border border-border bg-card p-4">
      <p dir="auto" className="text-lead text-sm font-medium whitespace-pre-wrap">{card.question}</p>
      {card.chosen !== null ? (
        <p className="text-xs text-success">{tr('conversation.youChose2', { options: card.options[card.chosen] ?? '' })}</p>
      ) : (
        <ul className="list-disc space-y-0.5 ps-5 text-xs text-muted-foreground">
          {card.options.map((label, index) => <li key={index}><bdi>{label}</bdi></li>)}
        </ul>
      )}
    </section>
  )
}
