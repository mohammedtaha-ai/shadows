// One job: the person's decision on a draft plan, on its card: what would be done, approve, send back.

import { useRef, useState } from 'react'
import type { Plan, PlanTask } from '@/api/workflows'
import { ApprovalNeeds, ApproveButton, usePlanApproval } from '@/app/workflows'
import { Button } from '@/components/ui/button'
import { Ltr, useMessages } from '@/i18n'
import { useCardMessage } from '../card-message'
import { CardMessageForm } from '../card-message-form'
import { returnFocus, useFocusReturn } from '../focus-return'
import { planDecisionMessages } from './plan-decision-messages'

const TASKS_SHOWN = 4
const PATHS_SHOWN = 3

export function PlanDecision({ plan, threadId }: { plan: Plan; threadId: string }) {
  const t = useMessages(planDecisionMessages)
  const approval = usePlanApproval(plan)
  const message = useCardMessage(threadId, `plan:${plan.id}`)
  const [writing, setWriting] = useState(message.text !== '')
  const [asked, setAsked] = useState(false)
  const [sent, setSent] = useState(false)
  const opener = useRef<HTMLButtonElement>(null)
  const pressed = useFocusReturn(message.sending)
  const locked = useRef(false)
  const words = message.text.trim()

  const sendBack = async (control: HTMLElement) => {
    if (locked.current) return
    locked.current = true
    pressed(control)
    try {
      if (!await message.send(t('sentBack', { title: plan.title, version: plan.version, revision: plan.revision, words }))) return
      setWriting(false)
      setSent(true)
    } finally {
      locked.current = false
    }
  }
  const unchecked = plan.tasks.filter(task => (task.contract?.checks ?? []).length === 0)

  return (
    <section aria-label={t('decision')} className="space-y-3 border-t border-accent-line/15 px-4 py-3">
      <div className="space-y-1.5">
        <h3 className="text-xs font-medium text-muted-foreground">{t('whatWillBeDone')}</h3>
        <ul className="space-y-1.5">
          {plan.tasks.slice(0, TASKS_SHOWN).map(task => <TaskLine key={task.id} task={task} />)}
        </ul>
        {plan.tasks.length > TASKS_SHOWN && (
          <p className="text-xs text-muted-foreground">{t('moreTasks', { count: plan.tasks.length - TASKS_SHOWN })}</p>
        )}
        {unchecked.length > 0 && (
          <p className="text-xs text-muted-foreground">
            {t(unchecked.length === 1 ? 'noCheckOne' : 'noCheckMany', { tasks: unchecked.map(task => `T${task.number}`).join(', ') })}
          </p>
        )}
      </div>
      <ApprovalNeeds approval={approval} />
      {writing ? (
        <CardMessageForm message={message} label={t('sendBackLabel')} hint={t('sendBackHint')} note={t('sendBackNote')}
          submit={t('sendBackSubmit')} dismiss={t('cancel')} busy={message.sending} opened={asked} canSubmit={words !== ''}
          onSubmit={control => void sendBack(control)}
          onDismiss={() => {
            message.setText('')
            setWriting(false)
            requestAnimationFrame(() => returnFocus(opener.current))
          }} />
      ) : sent && <p role="status" className="text-xs text-muted-foreground">{t('sentBackDone')}</p>}
      <div className="flex flex-wrap gap-2">
        <ApproveButton approval={approval} size="sm" />
        {!writing && (
          <Button ref={opener} type="button" size="sm" variant="outline" disabled={approval.pending} onClick={() => {
            setAsked(true)
            setSent(false)
            setWriting(true)
          }}>{t('sendBack')}</Button>
        )}
      </div>
    </section>
  )
}

function TaskLine({ task }: { task: PlanTask }) {
  const t = useMessages(planDecisionMessages)
  const checks = task.contract?.checks?.length ?? 0
  const hidden = task.writes.length - PATHS_SHOWN
  return (
    <li className="min-w-0 text-sm">
      <p className="text-foreground"><Ltr>{`T${task.number}`}</Ltr> <bdi>{task.title}</bdi></p>
      <p className="text-xs break-words text-muted-foreground">
        {task.writes.length === 0 ? t('writesNothing') : <>
          {t('writes')}{' '}
          {task.writes.slice(0, PATHS_SHOWN).map((path, at) => <span key={path}>{at > 0 && ' · '}<code className="font-mono"><Ltr>{path}</Ltr></code></span>)}
          {hidden > 0 && <> · {t('moreWrites', { count: hidden })}</>}
        </>}
        {checks > 0 && <> · {t(checks === 1 ? 'checkOne' : 'checkMany', { count: checks })}</>}
      </p>
    </li>
  )
}
