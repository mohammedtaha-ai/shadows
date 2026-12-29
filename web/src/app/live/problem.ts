// One job: Core's sentences about the live call's keys, in the person's language and time.
import { formatDate, said, tr } from '@/i18n'

const TIME = /\d{4}-\d\d-\d\dT[\d:.]+Z/g

export const clock = (time: string): string =>
  formatDate(new Date(time), { weekday: 'short', hour: 'numeric', minute: '2-digit' })

/** Core writes one sentence on each line. */
export const sentences = (message: string): string =>
  message.split('\n').map(line => said(line.replace(TIME, clock))).join(' ')

export const whyNot = (error: unknown): string =>
  error instanceof Error ? sentences(error.message) : tr('live.notOpened')
