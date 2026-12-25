// One job: what keeps a result waiting, in the few words that fit a row.

import type { Held } from '@/api/works'
import { useMessages } from '@/i18n'
import { listMessages } from './list-messages'

const WORD = {
  conflict: 'held_conflict', checks_not_passed: 'held_checks_not_passed', checking: 'held_checking', no_checks: 'held_no_checks', your_edits: 'held_your_edits',
  files_in_use: 'held_files_in_use', policy: 'held_policy', failed: 'held_failed', merge_under_way: 'held_merge_under_way', branch_moved: 'held_branch_moved',
} as const satisfies Record<Held['kind'], string>

/** Nothing for a kind this build has no words for. */
export function useHeldWord(): (kind: string) => string | undefined {
  const t = useMessages(listMessages)
  return kind => kind in WORD ? t(WORD[kind as Held['kind']]) : undefined
}
