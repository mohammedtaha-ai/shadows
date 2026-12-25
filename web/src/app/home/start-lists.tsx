// One job: the day under a new session's box, short enough to be read before writing.
import { cn } from 'cn'
import { Link } from '@tanstack/react-router'
import { ChevronRight } from 'lucide-react'
import { type ReactNode, useId, useState } from 'react'
import { useMessages } from '@/i18n'
import { homeMessages } from '../home-messages'
import { type Look, TASK_STATE_LOOK, useTaskStateWord } from '../task-state'
import { LookIcon } from '../task-state-mark'
import { FollowProjects } from './follow-projects'
import { type Day, type Placed, projectName, rowId, useStanding } from './feed'
import { useRowReturn } from './row-return'
import { StoppedRow, WaitingRow, WorkingRow } from './rows'
import { Rows, Section } from './section'
import { QUIET_LOOK, STOPPED_LOOK, inSentence, unsettledLook, useStandingWords } from './standing-words'
import { StandingLine } from './standing-line'
import { messageBox } from './start-place'

const NEEDS_SHOWN = 4
/** An opened line stays a glance: the rest is on the day's page. */
const FOLD_SHOWN = 8

/** A person comes here to write, unless they come back to a row. On a touch screen the keys would cover the lists. */
const toWrite = () => window.matchMedia('(pointer: coarse)').matches ? null : messageBox()

export function StartLists() {
  const standing = useStanding()
  const returned = useRowReturn(toWrite)
  return (
    <div className="mx-auto w-full max-w-176 space-y-4 px-4">
      <FollowProjects />
      <StandingLine standing={standing} on="start" />
      {standing.day !== undefined && <Lists day={standing.day} returned={returned} />}
    </div>
  )
}

function Lists({ day, returned }: { day: Day; returned: string | null }) {
  const t = useMessages(homeMessages)
  const working = useTaskStateWord()('working')
  const words = useStandingWords()
  const { waiting, stopped, working: atWork, unsettled } = day
  const [stop] = stopped
  const [busy] = atWork
  const [open] = unsettled
  const quiet = busy?.item.quiet === true
  const holds = (kind: string, rows: readonly Placed<{ at: Parameters<typeof rowId>[1] }>[]) => rows.some(({ item }) => rowId(kind, item.at) === returned)
  return (
    <>
      {waiting.length > 0 && <Section title={t('needsYou')} count={waiting.length} aside={waiting.length > NEEDS_SHOWN ? <All n={waiting.length} /> : undefined}>
        <Rows>{waiting.slice(0, NEEDS_SHOWN).map(of => <WaitingRow key={rowId(of.item.kind, of.item.at)} of={of} named />)}</Rows>
      </Section>}
      {(stop !== undefined || busy !== undefined) && <div className="divide-y divide-border/70 overflow-hidden rounded-xl border border-border bg-card">
        {stop !== undefined && <Fold look={STOPPED_LOOK[stop.item.cause]} startOpen={holds('stopped', stopped)} all={stopped.length}
          line={<>{t('stopped')}: {inSentence(words.cause(stop.item))}<At of={stop} /><Others n={stopped.length - 1} /></>}>
          {stopped.slice(0, FOLD_SHOWN).map(of => <StoppedRow key={rowId('stopped', of.item.at)} of={of} named />)}
        </Fold>}
        {busy !== undefined && <Fold look={quiet ? QUIET_LOOK : TASK_STATE_LOOK.working} startOpen={holds('working', atWork)} all={atWork.length}
          line={<>{working}: {quiet ? inSentence(words.quiet(busy.item.last_sign_at)) : <bdi dir="auto">{busy.item.title}</bdi>}<At of={busy} /><Others n={atWork.length - 1} /></>}>
          {atWork.slice(0, FOLD_SHOWN).map(of => <WorkingRow key={rowId('working', of.item.at)} of={of} named />)}
        </Fold>}
      </div>}
      {/* Nothing else to say, and yet not all clear: the page must not be silent about it. */}
      {waiting.length === 0 && stop === undefined && !day.clear && open !== undefined && (
        <Link to="/today" className="flex w-fit items-start gap-1.5 rounded-sm text-xs text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring">
          <LookIcon look={unsettledLook(open.item.kind)} className="mt-px" />
          <span>{t('unsettled')}: {inSentence(words.unsettled(open.item.kind))}<At of={open} /><Others n={unsettled.length - 1} /></span>
        </Link>
      )}
    </>
  )
}

/** Its project, apart from the words before it and in its own direction, as the rows tell it. */
function At({ of: { project } }: { of: Placed<unknown> }) {
  return <> · <bdi dir="auto">{projectName(project)}</bdi></>
}

function Others({ n }: { n: number }) {
  const t = useMessages(homeMessages)
  return n > 0 ? <> · {n === 1 ? t('andOne') : t('andMore', { n })}</> : null
}

function All({ n }: { n: number }) {
  const t = useMessages(homeMessages)
  return <Link to="/today" className="rounded-sm text-muted-foreground underline underline-offset-2 outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring">{t('all', { n })}</Link>
}

/** One line that says the most of what it holds, and opens where it stands. */
function Fold({ look, line, all, startOpen, children }: { look: Look; line: ReactNode; all: number; startOpen: boolean; children: ReactNode }) {
  const [open, setOpen] = useState(startOpen)
  const id = useId()
  return (
    <div>
      <button type="button" aria-expanded={open} aria-controls={id} onClick={() => setOpen(!open)}
        className="flex w-full items-start gap-3 px-4 py-2.5 text-start text-sm outline-none transition-colors hover:bg-muted/70 focus-visible:bg-muted focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset">
        <LookIcon look={look} className="mt-0.5 size-4" />
        <span className="min-w-0 flex-1 wrap-anywhere">{line}</span>
        <ChevronRight aria-hidden className={cn('mt-0.5 size-4 shrink-0 text-faint-foreground transition-transform duration-150 motion-reduce:transition-none', open ? 'rotate-90' : 'rtl:-scale-x-100')} />
      </button>
      <div id={id}>
        {open && <ul className="divide-y divide-border/70 border-t border-border/70">{children}</ul>}
        {open && all > FOLD_SHOWN && <p className="border-t border-border/70 px-4 py-2 text-xs"><All n={all} /></p>}
      </div>
    </div>
  )
}
