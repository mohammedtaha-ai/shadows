// One job: why a result waits, as a sentence that names the files or the checks and the next thing to do.

import { CircleAlert } from 'lucide-react'
import type { Held, PolicyRule } from '@/api/works'
import { useMessages } from '@/i18n'
import { Sentence } from '../sentence'
import { SystemWords } from '../system-words'
import { heldMessages } from './held-messages'
import { PathList } from './name-list'

/** The person's rule a result does not meet, or the one that is missing. */
export function RuleSentence({ rule }: { rule: PolicyRule }) {
  const t = useMessages(heldMessages)
  switch (rule.rule) {
    case 'no_policy': return t('ruleNoPolicy')
    case 'unreadable': return t('ruleUnreadable')
    case 'incomplete':
      if (rule.missing === 'max_files') return t('ruleMaxFiles')
      return rule.missing === 'max_lines' ? t('ruleMaxLines') : <Sentence text={t('ruleIncomplete')} values={{ missing: rule.missing }} />
    case 'sensitive': return <Sentence text={t('ruleSensitive')} values={{ path: rule.path, pattern: rule.pattern }} />
    case 'outside_project': return <Sentence text={t('ruleOutside')} values={{ path: rule.path }} />
    case 'too_many_files': return <Sentence text={t('ruleFiles')} values={{ files: rule.files, limit: rule.limit }} />
    case 'too_many_lines': return <Sentence text={t('ruleLines')} values={{ lines: rule.lines, limit: rule.limit }} />
    case 'binary': return <Sentence text={t('ruleBinary')} values={{ path: rule.path }} />
    case 'dependencies': return <Sentence text={t('ruleDependencies')} values={{ path: rule.path }} />
  }
}

/** `undoing`: the same obstacle, met on the way out of the person's files. */
export function HeldNotice({ reason, prefix, undoing = false, alert = false }: { reason: Held; prefix: string; undoing?: boolean; alert?: boolean }) {
  const t = useMessages(heldMessages)
  const out = undoing && reason.kind === 'conflict'
  return (
    <div role={alert ? 'alert' : undefined} data-held={reason.kind} className="flex items-start gap-2 rounded-lg border border-warning/40 bg-warning/10 p-3 text-sm">
      <CircleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
      <div className="min-w-0 space-y-1.5">
        <p>{t(out ? 'conflictUndo' : reason.kind)}{reason.kind === 'policy' && <> <RuleSentence rule={reason.rule} /></>}</p>
        {'files' in reason && <PathList label={t('filesLabel')} prefix={prefix} paths={reason.files} />}
        {'checks' in reason && <PathList label={t('checksLabel')} paths={reason.checks} />}
        <p className="text-muted-foreground">{t(out ? 'conflictUndoNext' : `${reason.kind}Next`)}</p>
        {reason.kind === 'failed' && <SystemWords message={reason.message} />}
      </div>
    </div>
  )
}
