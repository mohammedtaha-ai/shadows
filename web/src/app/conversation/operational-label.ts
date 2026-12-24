// One job: what a harness's operational label (a `meta` frame) means to a
// person, or that it means nothing worth a line.

import { activityMessages } from './activity-messages'
import { inEnglish, type Say } from './say'
import { Activity, type LucideIcon, Play, RefreshCw, Timer, Wrench } from 'lucide-react'

interface Shown {
  readonly icon: LucideIcon
  readonly text: string
}

/** Streaming bookkeeping the reply itself already shows. */
const SILENT = new Set([
  'stream_event',
  'message_start',
  'message_delta',
  'message_stop',
  'content_block_start',
  'content_block_stop',
  'ping',
])

const english = inEnglish(activityMessages)

export function describeLabel(label: string, say: Say<keyof (typeof activityMessages)['en']> = english): Shown | null {
  if (SILENT.has(label)) return null
  if (label === 'system/api_retry') return { icon: RefreshCw, text: say('labelRetry') }
  if (label.includes('rate_limit')) return { icon: Timer, text: say('labelRate') }
  if (label === 'system/init') return { icon: Play, text: say('labelStarted') }
  if (label === 'user') return { icon: Wrench, text: say('labelTool') }
  return { icon: Activity, text: label }
}
