// One job: the last look at an agent's words before the person sends them to a Planner as their own.

import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { type ReactNode, useId, useState } from 'react'
import { replyReachQuery } from '@/api/agent-reading'
import { harnessesQuery } from '@/api/harnesses'
import { projectsQuery } from '@/api/projects'
import { type Queued, type ThreadEntry, threadsQuery } from '@/api/threads'
import { Button, buttonVariants } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { useLocale, useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { ReadLine } from '../read-line'
import { passOnMessages } from './pass-on-messages'
import { type Destination, usePassOn } from './use-pass-on'

const field = 'w-full min-w-0 rounded-lg border border-input bg-input-background px-2 text-sm text-foreground disabled:opacity-50'

export function PassOnForm({ agent, reply, open, onClose }: {
  /** The agent who wrote the reply. */
  agent: string
  reply: ThreadEntry
  open: boolean
  /** `arrived` when the words are with the Planner, so nothing of this form is left to come back to. */
  onClose: (arrived: boolean) => void
}) {
  const t = useMessages(passOnMessages)
  const message = usePassOn(reply)
  const close = () => onClose(message.arrived !== undefined)
  const wordsId = useId()
  // Asked again at each opening: the person may have chosen other projects meanwhile.
  const reach = useQuery({ ...replyReachQuery(agent, reply.id), enabled: open, staleTime: 0 })
  const projects = useQuery(projectsQuery)
  const [picked, pick] = useState<string>()
  const offered = projects.data?.filter(project => reach.data?.project_ids.includes(project.id)) ?? []
  // The one there is, or the only one the words link to.
  const named = offered.filter(project => message.words.includes(`/projects/${project.id}`))
  const guess = offered.length === 1 ? offered[0] : named.length === 1 ? named[0] : undefined
  const project = picked === undefined ? guess : offered.find(one => one.id === picked)
  const planners = usePlanners(project?.id)
  const to = planners.chosen?.to
  const ready = to !== undefined && message.words.trim() !== ''
  const read = reach.data !== undefined && projects.data !== undefined
  const others = (reach.data?.drawn_on ?? []).filter(id => id !== project?.id)

  return (
    <Dialog open={open} onOpenChange={next => { if (!next) close() }}>
      <DialogContent className="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-xl" closeLabel={t('close')}>
        <DialogHeader className="pe-8">
          <DialogTitle className="leading-snug">{t('title')}</DialogTitle>
          <DialogDescription>{t('about')}</DialogDescription>
        </DialogHeader>
        {message.arrived !== undefined ? <Arrived {...message.arrived} onClose={close} /> : <>
          <div className="space-y-1.5">
            <label htmlFor={wordsId} className="block text-xs font-medium">{t('words')}</label>
            <textarea id={wordsId} dir="auto" rows={8} className={`${field} resize-y py-1.5`} disabled={message.sending}
              value={message.words} onChange={event => message.write(event.target.value)} />
            {!message.kept && <p role="status" className="text-xs text-muted-foreground">{t('wordsNotKept')}</p>}
          </div>
          <ReadLine read={[reach, projects]} reading={t('reading')} />
          {read && offered.length === 0 && <p role="status">{t('noProject')}</p>}
          {read && offered.length > 0 && <Labelled label={t('project')} hint={t('chosenOnly')}>
            <select className={`${field} h-8`} disabled={message.sending} value={project?.id ?? ''} onChange={event => pick(event.target.value)}>
              <option value="" disabled>{t('chooseProject')}</option>
              {offered.map(one => <option key={one.id} value={one.id}>{one.name}</option>)}
            </select>
          </Labelled>}
          {project !== undefined && <>
            <ReadLine read={planners.reads} reading={t('reading')} />
            {planners.choices !== undefined && (planners.choices.length === 0 ? <p role="status">{t('noPlanner')}</p>
              : <Labelled label={t('planner')}>
                <select className={`${field} h-8`} disabled={message.sending} value={planners.chosen?.value ?? ''}
                  onChange={event => planners.pick(event.target.value)}>
                  {planners.choices.map(one => <option key={one.value} value={one.value}>{one.label}</option>)}
                </select>
              </Labelled>)}
            {others.length > 0 && <AlsoFrom names={others.map(id => projects.data?.find(one => one.id === id)?.name ?? t('goneProject'))} />}
          </>}
          {message.error !== null && !message.sending && <ErrorLine error={message.error} />}
          <DialogFooter>
            <Button type="button" variant="outline" onClick={close}>{t('cancel')}</Button>
            <Button type="button" disabled={!ready || message.sending} onClick={() => { if (ready) message.send(to) }}>
              {t(message.sending ? 'sending' : 'send')}</Button>
          </DialogFooter>
        </>}
      </DialogContent>
    </Dialog>
  )
}

/** The programs a Planner runs on. */
const PROGRAMS = ['claude-code', 'codex']

interface Choice { value: string; label: string; to: Destination }

/** The project's conversations with its Planner, and a new one with each program that is ready. */
function usePlanners(projectId: string | undefined) {
  const t = useMessages(passOnMessages)
  const threads = useQuery({ ...threadsQuery(projectId ?? ''), enabled: projectId !== undefined })
  const harnesses = useQuery(harnessesQuery)
  const [picked, setPicked] = useState<{ projectId: string; value: string }>()
  let choices: Choice[] | undefined
  if (projectId !== undefined && threads.data !== undefined && harnesses.data !== undefined) {
    choices = [
      ...threads.data.filter(one => one.agent_role === 'planner' && one.removed_at === null && PROGRAMS.includes(one.harness))
        .map(one => ({ value: one.id, label: one.title, to: { kind: 'existing' as const, projectId, threadId: one.id } })),
      ...harnesses.data.filter(one => one.available && PROGRAMS.includes(one.kind))
        .map(one => ({ value: `new:${one.kind}`, label: t('newPlanner', { label: one.label }), to: { kind: 'new' as const, projectId, harness: one.kind } })),
    ]
    // The list reorders as conversations go on: what was offered first stays chosen until the person says otherwise.
    if (picked?.projectId !== projectId && choices[0] !== undefined) setPicked({ projectId, value: choices[0].value })
  }
  return {
    reads: [threads, harnesses],
    choices,
    chosen: picked?.projectId === projectId ? choices?.find(one => one.value === picked?.value) : undefined,
    pick: (value: string) => { if (projectId !== undefined) setPicked({ projectId, value }) },
  }
}

function Labelled({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <label className="block space-y-1.5">
      <span className="block text-xs font-medium">{label}</span>
      {children}
      {hint !== undefined && <span className="block text-xs text-muted-foreground">{hint}</span>}
    </label>
  )
}

/** What one project says must not walk into another unseen. */
function AlsoFrom({ names }: { names: readonly string[] }) {
  const t = useMessages(passOnMessages)
  const comma = useLocale().locale === 'ar' ? '، ' : ', '
  return (
    <p role="status" className="rounded-lg border border-warning/40 bg-warning/10 p-3">
      {t('alsoFrom')} {names.map((name, index) => <span key={index}>{index > 0 && comma}<bdi className="font-medium">{name}</bdi></span>)}. {t('alsoFromCheck')}
    </p>
  )
}

function Arrived({ projectId, threadId, queued, onClose }: { projectId: string; threadId: string; queued: Queued; onClose: () => void }) {
  const t = useMessages(passOnMessages)
  const said = queued.status === 'started' ? 'started' : queued.message.last_error == null ? 'waits' : 'stuck'
  return <>
    <p role="status">{t(said)}</p>
    <DialogFooter>
      <Button type="button" variant="outline" onClick={onClose}>{t('close')}</Button>
      <Link to="/projects/$projectId/threads/$threadId" params={{ projectId, threadId }} className={buttonVariants()}>{t('open')}</Link>
    </DialogFooter>
  </>
}
