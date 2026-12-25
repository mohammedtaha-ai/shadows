// One job: why a result waits, as a sentence that names the files or the checks and the next thing to do.

import { CircleAlert } from 'lucide-react'
import type { Held, PolicyRule, Work } from '@/api/works'
import { useMessages } from '@/i18n'
import { Sentence } from '../sentence'
import { SystemWords } from '../system-words'
import { ChecksNotPassed } from './checks-not-passed'
import { heldMessages } from './held-messages'
import { NameList, PathList } from './name-list'
import { NamedWork } from './work-name'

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
    case 'not_known': return t('ruleNotKnown')
    case 'takes_others': return t('ruleTakesOthers')
    case 'changed_after_report': return t('ruleChangedAfter')
    case 'unproven': return t('ruleUnproven')
    case 'tests_changed': return t('ruleTestsChanged')
    case 'risk_grew': return t('ruleRiskGrew')
    case 'wrote_outside': return t('ruleWroteOutside')
    case 'done_over_failure': return t('ruleDoneOver')
    default: return <Sentence text={t('ruleAnother')} values={{ rule: (rule as { rule: string }).rule }} />
  }
}

/** What a rule's sentence points at. */
function RuleNames({ work, rule }: { work: Pick<Work, 'project_id' | 'prefix'>; rule: PolicyRule }) {
  const t = useMessages(heldMessages)
  switch (rule.rule) {
    case 'takes_others': return <NameList label={t('worksLabel')} names={rule.works.map(id => ({ key: id, name: <NamedWork projectId={work.project_id} id={id} /> }))} />
    case 'unproven': return <NameList label={t('linesLabel')} names={rule.items.map(item => ({ key: item, name: <bdi>{item}</bdi> }))} />
    case 'tests_changed': return <PathList label={t('filesLabel')} prefix={work.prefix} paths={rule.paths} />
    case 'risk_grew': return <PathList label={t('filesLabel')} paths={rule.paths} />
    case 'wrote_outside': return <PathList label={t('filesLabel')} paths={rule.paths} shown={3} />
    default: return null
  }
}

const SAID = ['conflict', 'checks_not_passed', 'no_checks', 'your_edits', 'files_in_use', 'policy', 'failed', 'merge_under_way', 'branch_moved'] as const
type Said = (typeof SAID)[number]

/** `undoing`: the same obstacle, met on the way out of the person's files. */
export function HeldNotice({ work, reason, undoing = false, alert = false }: {
  work: Pick<Work, 'project_id' | 'prefix'>
  reason: Held
  undoing?: boolean
  alert?: boolean
}) {
  const t = useMessages(heldMessages)
  const said = undoing && reason.kind === 'conflict' ? 'conflictUndo' : SAID.includes(reason.kind as Said) ? reason.kind as Said : 'another'
  return (
    <div role={alert ? 'alert' : undefined} data-held={reason.kind} className="flex items-start gap-2 rounded-lg border border-warning/40 bg-warning/10 p-3 text-sm">
      <CircleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
      <div className="min-w-0 space-y-1.5">
        <p>{said === 'another' ? <Sentence text={t('another')} values={{ kind: reason.kind }} /> : t(said)}{reason.kind === 'policy' && <> <RuleSentence rule={reason.rule} /></>}</p>
        {reason.kind === 'policy' && <RuleNames work={work} rule={reason.rule} />}
        {'files' in reason && <PathList label={t('filesLabel')} prefix={work.prefix} paths={reason.files} />}
        {reason.kind === 'checks_not_passed' && <ChecksNotPassed {...reason} />}
        <p className="text-muted-foreground">{t(`${said}Next`)}</p>
        {reason.kind === 'failed' && <SystemWords message={reason.message} />}
      </div>
    </div>
  )
}
