// One job: keeping the ledger where the tabs of this browser change it one after the other.
import type { Ledger } from './ledger'

const NAME = 'shadows.news'
const STORE = 'ledger'
const ONLY = 'one'

/** A tab the browser refuses storage keeps its own. */
let own: Ledger | undefined

/** Hands `change` the ledger and keeps the one it answers. No other tab comes between; `localStorage`
 * could show this tab what it held before another one wrote. */
export async function changeLedger<T extends { ledger: Ledger | undefined }>(change: (ledger: Ledger | undefined) => T): Promise<T> {
  try {
    const database = await opened()
    try {
      return await new Promise((resolve, reject) => {
        let answer: T
        const turn = database.transaction(STORE, 'readwrite')
        const store = turn.objectStore(STORE)
        const read = store.get(ONLY) as IDBRequest<Ledger | undefined>
        read.onsuccess = () => {
          answer = change(read.result)
          if (answer.ledger === undefined) store.delete(ONLY)
          else store.put(answer.ledger, ONLY)
        }
        turn.oncomplete = () => resolve(answer)
        turn.onabort = () => reject(turn.error ?? new Error('the ledger was not kept'))
      })
    } finally {
      database.close()
    }
  } catch {
    const answer = change(own)
    own = answer.ledger
    return answer
  }
}

function opened(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const asked = indexedDB.open(NAME, 1)
    asked.onupgradeneeded = () => { asked.result.createObjectStore(STORE) }
    asked.onsuccess = () => resolve(asked.result)
    asked.onerror = () => reject(asked.error ?? new Error('no ledger'))
  })
}
