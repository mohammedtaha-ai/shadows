// One job: the project files an agent changed itself, with why and how much could go wrong.

import { cn } from 'cn'
import { ShieldAlert } from 'lucide-react'
import { type ChangeReason, type ChangeRule, type ChangeWeight, type ProjectChange, readProjectChange, type WhyApart } from '@/api/project-changes'
import type { ThreadEntry } from '@/api/threads'
import { Button } from '@/components/ui/button'
import { Ltr, useMessages } from '@/i18n'
import { activityMessages } from './activity-messages'
import { changeMessages } from './change-messages'
import { offerToComposer } from './composer-inbox'
import { OwnChangeActions } from './own-change'

/** How many files the words put in the message box name. */
const NAMED = 5

const WHY = {
  only_words: 'onlyWords', sensitive: 'sensitive', agent_instructions: 'agentInstructions', stored_data: 'storedData',
  access: 'access', money: 'money', dependencies: 'dependencies', api_contract: 'apiContract',
  whole_project: 'wholeProject', used_by_task: 'usedByTask', asked: 'asked', removed: 'removed',
} as const satisfies Record<ChangeRule, keyof typeof changeMessages.en>

const APART = {
  permission_ended: 'apartEnded', other_files: 'apartOther', unreadable_setting: 'apartUnread',
} as const satisfies Record<WhyApart, keyof typeof changeMessages.en>

/** What in each file could go wrong, a line for each reason. */
export function ChangeReasons({ reasons }: { reasons: readonly ChangeReason[] }) {
  const t = useMessages(changeMessages)
  return (
    <ul className="space-y-0.5 text-xs text-muted-foreground">
      {reasons.map(({ path, rule }) => (
        <li key={`${path}:${rule}`}>
          {path !== null && <><span className="font-mono text-2xs break-all"><Ltr>{path}</Ltr></span>{': '}</>}
          {/* A rule a newer Core knows and this page does not. */}
          {rule in WHY ? t(WHY[rule]) : rule}
        </li>
      ))}
    </ul>
  )
}

function Weight({ weight, change }: { weight: ChangeWeight; change: ProjectChange }) {
  const t = useMessages(changeMessages)
  const { tier, byName } = weight
  // The line for a light change says it already, and a deleted file is marked in the list.
  const reasons = tier === 'shared' || tier === 'guarded' ? weight.reasons : []
  const all = change.paths.length + change.more
  return (
    <div className="space-y-1.5 border-t border-border/60 pt-1.5">
      <p className={cn('flex items-start gap-1.5', tier === 'guarded' && 'font-medium text-warning')}>
        {tier === 'guarded' && <ShieldAlert aria-hidden className="mt-0.5 size-3.5 shrink-0" />}
        {t(tier)}
      </p>
      {reasons.length > 0 && <ChangeReasons reasons={reasons} />}
      {byName > 0 && <p className="text-muted-foreground">{byName >= all ? t('namesOnly') : t('someByName', { count: byName })}</p>}
      {!change.onlySaid && change.own === null && <p className="text-muted-foreground">{t('inFolder')}</p>}
    </div>
  )
}

/** The project files that changed in a turn: the agent's own with its reason, or that it gave
 * none, and those a writer nobody knows changed, which are never called the agent's. */
export function ProjectChangeLine({ entry, readOnly = false }: { entry: ThreadEntry; readOnly?: boolean }) {
  const say = useMessages(activityMessages)
  const t = useMessages(changeMessages)
  const change = readProjectChange(entry.card)
  const { paths, more, reason, weight, own } = change
  /** A turn left it in the conversation's own work; until then a note only says what comes. */
  const left = own !== null && (own.result !== null || own.unsettled.length > 0) ? own : null
  const planIt = () => {
    const files = paths.slice(0, NAMED).join(say('listJoin'))
    const unnamed = more + Math.max(0, paths.length - NAMED)
    offerToComposer({ text: t('planFor', { files: unnamed > 0 ? t('andMore', { files, count: unnamed }) : files }), images: [] })
  }
  // Shadows asks about a guarded one itself.
  const plan = weight?.tier === 'shared' && !readOnly
    ? <Button type="button" size="sm" variant="outline" onClick={planIt}>{t('makePlan')}</Button> : null
  return (
    <section aria-label={say('projectChange')} className="surface-panel space-y-1.5 rounded-xl p-3 text-xs">
      <p className="font-medium text-secondary-foreground">
        {left !== null ? t('apartFiles') : change.onlySaid ? t('saidFiles') : say('changedFiles')}
      </p>
      <ul className="space-y-0.5 text-2xs text-muted-foreground">
        {paths.map(path => (
          <li key={path} className="break-all">
            <span className="font-mono"><Ltr>{path}</Ltr></span>
            {weight?.gone.includes(path) && <span className="text-warning"> · {t('deleted')}</span>}
          </li>
        ))}
      </ul>
      {more > 0 && <p className="text-muted-foreground">{say('moreFiles', { count: more })}</p>}
      <p dir="auto" className={cn('text-foreground', reason === null && 'text-faint-foreground')}>
        {reason ?? say(change.unknownWriter ? 'unknownWriter' : 'noReason')}
      </p>
      {weight && <Weight weight={weight} change={change} />}
      {change.permissionOver && <p className="text-warning">{t('permissionOver')}</p>}
      {own?.apart && <p className="text-muted-foreground">{t(APART[own.apart])}</p>}
      {left !== null ? <OwnChangeActions own={left} change={change} threadId={entry.thread_id} readOnly={readOnly}>{plan}</OwnChangeActions> : plan}
    </section>
  )
}
