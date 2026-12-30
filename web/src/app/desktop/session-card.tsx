// One job: one Claude Code session: whose turn it is, which session it is, its last step and last words.
import { useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { cn } from 'cn'
import { CircleCheck, CircleStop, Hourglass, LoaderCircle } from 'lucide-react'
import { ago } from '@/app/ago'
import { Button } from '@/components/ui/button'
import { Panel } from '@/components/ui/panel'
import type { Session } from '@/desktop'
import { formatDate, tr } from '@/i18n'
import { plainWords } from './plain-words'

const STATES = {
  waiting: { label: tr('desktop.waitingForYou'), Icon: Hourglass, tone: 'glow', badge: 'bg-warning/15 text-warning', icon: '' },
  running: { label: tr('desktop.working'), Icon: LoaderCircle, tone: 'panel', badge: 'bg-accent text-accent-foreground', icon: 'motion-safe:animate-spin' },
  idle: { label: tr('desktop.turnFinished'), Icon: CircleCheck, tone: 'panel', badge: 'bg-muted text-muted-foreground', icon: '' },
  ended: { label: tr('desktop.ended'), Icon: CircleStop, tone: 'inset', badge: 'text-muted-foreground', icon: '' },
} as const

const projectName = (path: string) => path.split(/[\\/]/).filter(Boolean).at(-1) ?? path

/** The hour is enough for today; an older start names its day. */
function startedAt(iso: string, now: number): string {
  const at = new Date(iso)
  const today = at.toDateString() === new Date(now).toDateString()
  return formatDate(at, { ...(today ? {} : { month: 'short', day: 'numeric' }), hour: 'numeric', minute: '2-digit' })
}

export function SessionCard({ session, now }: { session: Session; now: number }) {
  const { label, Icon, tone, badge, icon } = STATES[session.state]
  const quiet = session.state === 'ended'
  return (
    <Panel tone={tone} className="space-y-3">
      <header className="space-y-1">
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
          <h3 className={cn('min-w-0 text-sm font-semibold break-words', quiet && 'text-muted-foreground')}>
            <bdi>{session.project ? projectName(session.project) : tr('desktop.unknownProject')}</bdi>
          </h3>
          <code title={session.id} className="font-mono text-xs text-muted-foreground">{session.id.slice(0, 8)}</code>
          <span className={cn('ms-auto inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-xs font-medium', badge)}>
            <Icon aria-hidden className={cn('size-3.5', icon)} />{label}
          </span>
        </div>
        {session.project && <p className="text-xs break-all text-muted-foreground"><bdi dir="ltr">{session.project}</bdi></p>}
        <p className="flex flex-wrap gap-x-4 text-xs text-muted-foreground">
          <span>{tr('desktop.lastActive', { ago: ago(session.updatedAt, now) })}</span>
          <span>{tr('desktop.startedAt', { time: startedAt(session.startedAt, now) })}</span>
        </p>
      </header>
      {(session.lastStep || session.lastMessage) && <dl className={cn('space-y-2 text-sm', quiet && 'text-muted-foreground')}>
        {session.lastStep && <Fact label={tr('desktop.lastStep')}>
          <p dir="auto" className="text-start break-words">{session.lastStep.summary}</p>
        </Fact>}
        {session.lastMessage && <Fact label={tr('desktop.claudeSaid')}><LastWords markdown={session.lastMessage} /></Fact>}
      </dl>}
    </Panel>
  )
}

function Fact({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="gap-x-3 sm:flex">
      <dt className="shrink-0 text-xs leading-5 text-muted-foreground sm:w-24">{label}</dt>
      <dd className="min-w-0 flex-1">{children}</dd>
    </div>
  )
}

/** Two lines of what Claude said, and the rest when the person asks for it. */
function LastWords({ markdown }: { markdown: string }) {
  const words = useMemo(() => plainWords(markdown), [markdown])
  const text = useRef<HTMLParagraphElement>(null)
  const [all, setAll] = useState(false)
  const [cut, setCut] = useState(false)
  useLayoutEffect(() => {
    const shown = text.current
    if (shown === null || all) return
    const measure = () => setCut(shown.scrollHeight > shown.clientHeight + 1)
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(shown)
    return () => observer.disconnect()
  }, [words, all])
  return <>
    <p ref={text} dir="auto" className={cn('max-w-[75ch] text-start break-words', all ? 'whitespace-pre-wrap [unicode-bidi:plaintext]' : 'line-clamp-2')}>{words}</p>
    {(cut || all) && <Button variant="link" size="xs" className="mt-1 px-0 text-accent-line" aria-expanded={all} onClick={() => setAll(!all)}>
      {all ? tr('desktop.showLess') : tr('desktop.showMore')}
    </Button>}
  </>
}
