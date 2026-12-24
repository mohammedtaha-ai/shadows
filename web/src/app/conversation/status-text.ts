// One job: a status word Core sent, as the reader's language says it; one not known stays as sent.

import { conversationMessages } from './conversation-messages'

type Key = keyof (typeof conversationMessages)['en']
const KNOWN: Readonly<Record<string, Key>> = {
  pending: 'status_pending',
  in_progress: 'status_in_progress',
  running: 'status_running',
  completed: 'status_completed',
  failed: 'status_failed',
  stopped: 'status_stopped',
}

export function statusText(status: string, t: (key: Key) => string): string {
  const key = KNOWN[status]
  return key === undefined ? status : t(key)
}
