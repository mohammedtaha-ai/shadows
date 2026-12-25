// One job: naming everything that works, and letting the person choose what of it stops.
import { Check, CircleAlert, LoaderCircle } from 'lucide-react'
import { Fragment, type ReactNode, useEffect, useRef, useState } from 'react'
import { taskLabel } from '@/api/task-label'
import { projectName, useAgo, useStanding, useStandingWords } from '@/app/home'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { Ltr, useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { adrift } from '../focus-return'
import { stopAllMessages } from './messages'
import { nameOf, type Stops, type Told, type Working } from './use-stops'

export function StopAllDialog({ open, onOpenChange, stops }: { open: boolean; onOpenChange: (open: boolean) => void; stops: Stops }) {
  const cancel = useRef<HTMLButtonElement>(null)
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent showCloseButton={false} initialFocus={cancel}
        // What opened it may be gone: the button goes with the last thing that worked, the palette at once.
        finalFocus={() => ['[data-stop-all]', '[data-composer-input] textarea', 'main a[href], main button']
          .map(place => document.querySelector<HTMLElement>(place)).find(place => place !== null) ?? true}
        className="max-h-[calc(100dvh-2rem)] grid-rows-[auto_minmax(0,1fr)_auto]">
        <Content stops={stops} cancel={cancel} onClose={() => onOpenChange(false)} />
      </DialogContent>
    </Dialog>
  )
}

/** Mounted anew each time it opens: what is there then is chosen, and what comes later is not. */
function Content({ stops: { told, stop }, cancel, onClose }: { stops: Stops; cancel: React.RefObject<HTMLButtonElement | null>; onClose: () => void }) {
  const t = useMessages(stopAllMessages)
  const words = useStandingWords()
  const { read, day } = useStanding()
  const working = day?.working ?? []
  const [first] = useState(() => new Set(working.map(nameOf)))
  const [chosen, setChosen] = useState<ReadonlyMap<string, boolean>>(new Map())
  const readAt = read.data?.read_at ?? 0
  const now = new Map(working.map(row => [nameOf(row), row]))

  /** What became of it, until a later reading says that it works again. */
  const said = (name: string): Told | undefined => {
    const one = told.get(name)
    const over = one?.state === 'stopped' || one?.state === 'ended'
    return over && now.has(name) && readAt > one.at ? undefined : one
  }
  const rows = [...new Map([...[...told].map(([name, { row }]) => [name, row] as const), ...now])]
    .sort(([, a], [, b]) => a.item.started_at - b.item.started_at)
  const isChosen = (name: string) => said(name) === undefined && (chosen.get(name) ?? first.has(name))
  const choose = (names: readonly string[], on: boolean) => setChosen(before => new Map([...before, ...names.map(name => [name, on] as const)]))
  const picked = rows.filter(([name]) => isChosen(name))
  const left = rows.some(([name]) => said(name) === undefined)
  const pressed = [...told.values()]
  const isFresh = (name: string) => !first.has(name) && !told.has(name)
  const send = () => {
    choose(picked.map(([name]) => name), false)
    stop(picked.map(([, row]) => row))
  }

  const atWork = new Set(working.map(({ item }) => item.at.thread_id))
  const held = new Set((day?.waiting ?? []).filter(({ item }) => (item.kind === 'permission' || item.kind === 'question') && !atWork.has(item.at.thread_id))
    .map(({ item }) => item.at.thread_id))
  const unread = (day?.unread ?? []).filter(({ part }) => part === 'turns' || part === 'runs')

  // A pressed control goes, or is disabled. The keyboard then stands on what became of it, where a second Enter
  // does nothing; the next Tab is the button that closes. The dialog itself begins on that button, a moment after
  // it is drawn.
  const status = useRef<HTMLParagraphElement>(null)
  const begun = useRef(false)
  useEffect(() => { if (begun.current && adrift()) status.current?.focus() })

  return <>
    <div className="space-y-2">
      <DialogTitle>{t('title')}</DialogTitle>
      <DialogDescription>{t('about')}</DialogDescription>
    </div>
    <div className="-mx-1 min-h-0 space-y-3 overflow-y-auto px-1">
      {rows.length === 0 && <p className="text-muted-foreground">{t('nothing')}</p>}
      {left && <p className="text-xs text-muted-foreground">{t('leaveOut')}</p>}
      {rows.length > 0 && <ul aria-label={t('list')} className="divide-y divide-border overflow-hidden rounded-lg border border-border">
        {rows.map(([name, row]) => (
          <Row key={name} row={row} told={said(name)} works={now.has(name)} later={readAt} fresh={isFresh(name)}
            chosen={isChosen(name)} onChoose={on => choose([name], on)} onRetry={() => stop([row])} />
        ))}
      </ul>}
      <div className="space-y-1.5 text-xs text-muted-foreground">
        {unread.length > 0 && <Warning>
          {t('unread')}{' '}
          {unread.map(({ part, projects }, index) => <Fragment key={part}>
            {index > 0 && t('comma')}{words.part(part)}
            {projects.length > 0 && <> ({projects.map((project, at) => <Fragment key={project.project_id}>{at > 0 && t('comma')}<bdi>{projectName(project)}</bdi></Fragment>)})</>}
          </Fragment>)}. {t('mayGoOn')}
        </Warning>}
        {read.error !== null && <Warning>{t('old')}</Warning>}
        {held.size > 0 && <p>{t('waiting', { n: held.size })}</p>}
        {rows.some(([, { item }]) => item.at.attempt_id !== null) && <p>{t('plannerTold')}</p>}
        <p>{t('unlisted')}</p>
      </div>
    </div>
    <div className="flex flex-wrap items-center justify-end gap-2">
      <p ref={status} role="status" tabIndex={-1} className="me-auto text-xs text-muted-foreground outline-none">
        <Count told={pressed} fresh={rows.filter(([name]) => isFresh(name)).length} />
      </p>
      <Button ref={cancel} type="button" variant="outline" onFocus={() => { begun.current = true }} onClick={onClose}>{t(pressed.length > 0 || !left ? 'close' : 'cancel')}</Button>
      {left && <Button type="button" variant="destructive" disabled={picked.length === 0} onClick={send}>{t('stop', { n: picked.length })}</Button>}
    </div>
  </>
}

function Row({ row: { project, item }, told, works, later, fresh, chosen, onChoose, onRetry }: {
  row: Working
  told: Told | undefined
  /** The newest reading still holds it. */
  works: boolean
  /** When that reading was made. */
  later: number
  fresh: boolean
  chosen: boolean
  onChoose: (on: boolean) => void
  onRetry: () => void
}) {
  const t = useMessages(stopAllMessages)
  const words = useStandingWords()
  const ago = useAgo()
  const text = (
    <span className="min-w-0 flex-1 space-y-0.5">
      <span className="flex gap-1.5">
        {item.at.task !== null && <span className="shrink-0 text-muted-foreground"><Ltr>{taskLabel(item.at.task)}</Ltr></span>}
        <bdi dir="auto" className="block w-fit max-w-full min-w-0 font-medium wrap-anywhere">{item.title}</bdi>
      </span>
      <span className="block text-xs text-muted-foreground">
        <bdi>{projectName(project)}</bdi> · <bdi>{words.agent(item.agent)}</bdi> · <bdi>{ago(item.started_at * 1000)}</bdi>
      </span>
      {/* A stopped turn sends nothing on; a task's messages are its executor's own. */}
      {item.queued > 0 && item.at.attempt_id === null && <span className="block text-xs text-muted-foreground">{t('queued', { n: item.queued })}</span>}
      {fresh && <span className="block text-xs text-warning">{t('fresh')}</span>}
    </span>
  )
  if (told === undefined) {
    return (
      <li>
        <label className="flex cursor-pointer items-start gap-3 px-3 py-2.5 hover:bg-muted/60">
          <input type="checkbox" className="mt-0.5 size-4 shrink-0" checked={chosen} onChange={event => onChoose(event.target.checked)} />
          {text}
        </label>
      </li>
    )
  }
  return (
    <li className="flex items-start gap-3 px-3 py-2.5">
      <Icon state={told.state} />
      <span className="min-w-0 flex-1 space-y-1">
        {text}
        <Became told={told} gone={!works && later > told.at} onRetry={onRetry} />
      </span>
    </li>
  )
}

function Icon({ state }: { state: Told['state'] }) {
  if (state === 'stopping') return <LoaderCircle aria-hidden className="mt-0.5 size-4 shrink-0 animate-spin text-muted-foreground motion-reduce:animate-none" />
  if (state === 'stopped' || state === 'ended') return <Check aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
  // A refusal's own line carries its sign.
  return state === 'open' ? <CircleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" /> : <span className="size-4 shrink-0" />
}

function Became({ told: { state, error }, gone, onRetry }: { told: Told; gone: boolean; onRetry: () => void }) {
  const t = useMessages(stopAllMessages)
  if (state === 'stopping' || state === 'stopped' || state === 'ended') return <span className="block text-xs font-medium">{t(state)}</span>
  // A stop whose answer was lost may have worked all the same.
  if (gone) return <span className="block text-xs font-medium">{t('gone')}</span>
  if (error !== undefined) return <ErrorLine error={error} onRetry={onRetry} />
  return (
    <span className="block text-xs">
      {t('open')} <button type="button" className="underline" onClick={onRetry}>{t('retry')}</button>
    </span>
  )
}

/** Said once, when the last answer is in. What is new may stand below what the list shows, so it is counted too. */
function Count({ told, fresh }: { told: readonly Told[]; fresh: number }) {
  const t = useMessages(stopAllMessages)
  const count = (...states: Told['state'][]) => told.filter(({ state }) => states.includes(state)).length
  if (count('stopping') > 0) return t('stopping')
  const parts = [
    ['countStopped', count('stopped')], ['countEnded', count('ended')], ['countLeft', count('refused', 'open')], ['countFresh', fresh],
  ] as const
  return parts.filter(([, n]) => n > 0).map(([key, n]) => t(key, { n })).join(' ')
}

function Warning({ children }: { children: ReactNode }) {
  return (
    <p className="flex items-start gap-1.5">
      <CircleAlert aria-hidden className="mt-px size-3.5 shrink-0 text-warning" />
      <span>{children}</span>
    </p>
  )
}
