// One job: asking for a reading of every project again, once for all that is announced close together.
import type { QueryClient, QueryKey } from '@tanstack/react-query'

const asking = new WeakMap<QueryClient, Map<string, { again: boolean }>>()

/** Each such reading asks every part of Core, and ten projects can report at once: what is announced
 * while one runs is answered by one more after it, never by one each. */
export async function askAgain(client: QueryClient, queryKey: QueryKey): Promise<void> {
  const running = asking.get(client) ?? new Map<string, { again: boolean }>()
  asking.set(client, running)
  const name = JSON.stringify(queryKey)
  const other = running.get(name)
  if (other !== undefined) { other.again = true; return }
  const mine = { again: false }
  running.set(name, mine)
  const read = () => client.invalidateQueries({ queryKey }, { cancelRefetch: false })
  try {
    // One already under way may have passed the part that just changed: it ends first, then a new one.
    if (client.isFetching({ queryKey }) > 0) await read()
    do {
      mine.again = false
      await read()
    } while (mine.again)
  } finally {
    running.delete(name)
  }
}
