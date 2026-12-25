// One job: what Shadows' own checks of a commit came to, in one sentence with the tone it earns.

import type { Confirmation } from '@/api/runs'
import { taskLabel } from '@/api/task-label'
import { useMessages } from '@/i18n'
import { proofMessages } from '../proof-messages'

export interface Result {
  words: string
  /** Every check passed, at the commit that was reported. */
  good: boolean
  /** Something a person should look at before the word done. */
  doubt: boolean
}

export function useConfirmationWords(): (confirmation: Confirmation) => Result {
  const t = useMessages(proofMessages)
  return ({ state, head, waiting_for: wait, checked_commit: where }) => {
    const sha = head?.slice(0, 7)
    const at = sha === undefined ? (where === 'another' ? t('atSeveral') : '')
      : t(where === 'same' ? 'atReported' : where === 'another' ? 'atOther' : 'at', { sha })
    switch (state) {
      case 'none': return { words: t('none'), good: false, doubt: false }
      case 'running': return { words: t('running'), good: false, doubt: false }
      case 'waiting': return { words: waiting(), good: false, doubt: false }
      case 'passed': return { words: t('passed', { at }), good: where !== 'another', doubt: where === 'another' }
      case 'partly_proved': return { words: t('partly', { at }), good: false, doubt: true }
      case 'proved_nothing': return { words: t('nothing', { at }), good: false, doubt: true }
      case 'not_passed': return { words: t('notPassed', { at }), good: false, doubt: true }
    }
    function waiting(): string {
      if (wait?.kind === 'recheck') return t('waitRecheck')
      if (wait?.task == null) return t('waitQuiet')
      return t(wait.kind === 'executor' ? 'waitExecutor' : 'waitCheck', { task: taskLabel(wait.task) })
    }
  }
}

export const resultTone = ({ good, doubt }: Result) => good ? 'text-success' : doubt ? 'text-warning' : 'text-muted-foreground'
