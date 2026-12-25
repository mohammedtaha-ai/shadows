// One job: what a check that passed says without the work it judges, in one sentence under that check.

import { type CheckResult, type CheckWitness, hollow } from '@/api/runs'
import { useMessages } from '@/i18n'
import { Sentence } from './sentence'
import { witnessMessages } from './witness-messages'

/** Enough names to know which files are meant. */
const NAMED = 5

export function WitnessLine({ check }: { check: CheckResult }) {
  const t = useMessages(witnessMessages)
  if (check.witness == null) return null
  return <p className={`text-xs break-words ${hollow(check) ? 'text-warning' : 'text-muted-foreground'}`}>{sentence(check.witness)}</p>

  function sentence({ said, why, tests, files }: CheckWitness) {
    if (said === 'fails_without') return t('fails_without')
    // A test that stood before the work and passes either way does its own job.
    if (said === 'passes_without') return t(tests.length > 0 ? 'passes_without' : 'stoodBefore')
    if (why === 'subject_is_new' || why === 'only_called') return t(why)
    // The reason goes in first: its own `{files}` is then a place in the one sentence.
    const text = t(said === 'not_tried' ? 'not_tried' : 'could_not', { why: t(why ?? 'failed') })
    return <Sentence text={text} values={{ files: files.slice(0, NAMED).join(', ') + (files.length > NAMED ? ' …' : '') }} />
  }
}
