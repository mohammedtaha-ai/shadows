import type { QueryClient } from '@tanstack/react-query'
import type { components } from './schema'
import { historyKey, refreshProjected, type History, type ThreadEntry } from './threads'
import { client, unwrap } from './transport'

type Queued = components['schemas']['Queued']

/** A question the Planner asked, as its entry's card carries it. `chosen` is the answered option's index.
 * `threadId` is the thread asked, which a fork's copy keeps; null on a card written before it was recorded. */
export interface QuestionCard {
  questionId: string
  threadId: string | null
  question: string
  options: string[]
  chosen: number | null
}

/** The card of a `PersonQuestion` entry, or `null` when it is missing or unreadable. */
export function readQuestionCard(card: ThreadEntry['card']): QuestionCard | null {
  if (card === null) return null
  const { question_id: questionId, thread_id: threadId, question, options, chosen } = card
  if (typeof questionId !== 'string' || typeof question !== 'string' || !Array.isArray(options)) return null
  const labels = options.map(option => (option as { label?: unknown } | null)?.label)
  if (!labels.every((label): label is string => typeof label === 'string')) return null
  return {
    questionId,
    threadId: typeof threadId === 'string' ? threadId : null,
    question,
    options: labels,
    chosen: typeof chosen === 'number' ? chosen : null,
  }
}

/** The person's click on option `option`: their message to the Planner. A second answer is refused as a conflict. */
export function answerQuestion(
  threadId: string,
  questionId: string,
  option: number,
  commandId: string,
): Promise<Queued> {
  return unwrap(
    client.POST('/api/threads/{id}/questions/{question}/answer', {
      params: { path: { id: threadId, question: questionId } },
      body: { command_id: commandId, option },
    }),
  )
}

/** Writes the choice into the loaded entry's card and reads that entry again: rewriting the card
 * writes no journal event, so no live frame follows. Without `option`, only reads it again. */
export async function saveAnsweredQuestion(
  queryClient: QueryClient,
  threadId: string,
  questionId: string,
  option?: number,
): Promise<void> {
  const asked = (entry: ThreadEntry) => readQuestionCard(entry.card)?.questionId === questionId
  const ids = queryClient.getQueryData<History>(historyKey(threadId))?.items.filter(asked).map(entry => entry.id) ?? []
  if (option !== undefined) {
    queryClient.setQueryData<History>(historyKey(threadId), history => history && {
      ...history,
      items: history.items.map(entry => asked(entry) ? { ...entry, card: { ...entry.card, chosen: option } } : entry),
      revision: history.revision + 1,
    })
  }
  // A read that fails leaves the card as written; the next one corrects it.
  await refreshProjected(queryClient, threadId, ids).catch(() => {})
}
