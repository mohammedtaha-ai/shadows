// One job: a day's lists in full: what needs the person, what stopped, what works and what is not settled.
import type { ReactNode } from 'react'
import type { ProjectStanding } from '@/api/standing'
import { useMessages } from '@/i18n'
import { homeMessages } from '../home-messages'
import { useTaskStateWord } from '../task-state'
import { type Day, projectName, rowId } from './feed'
import { StoppedRow, UnsettledRow, WaitingRow, WorkingRow } from './rows'
import { Rows, Section } from './section'

/** More rows than this are easier to read project by project. */
const TOGETHER = 8

/** A list that holds nothing is left out: whether that means anything is for the line over the lists to say.
 * `workingAside` stands beside the heading of what works. */
export function DaySections({ day, named = false, workingAside }: { day: Day; named?: boolean; workingAside?: ReactNode }) {
  const t = useMessages(homeMessages)
  const working = useTaskStateWord()('working')
  return (
    <>
      {day.waiting.length > 0 && <Section title={t('needsYou')} count={day.waiting.length}><WaitingList rows={day.waiting} named={named} /></Section>}
      {(day.stopped.length > 0 || day.olderStopped > 0) && <Section title={t('stopped')} count={day.stopped.length}>
        {day.stopped.length > 0 && <Rows>{day.stopped.map(of => <StoppedRow key={rowId('stopped', of.item.at)} of={of} named={named} />)}</Rows>}
        {day.olderStopped > 0 && <p className="text-xs text-muted-foreground">{t('olderStopped', { n: day.olderStopped })}</p>}
      </Section>}
      {day.working.length > 0 && <Section title={working} count={day.working.length} aside={workingAside}>
        <Rows>{day.working.map(of => <WorkingRow key={rowId('working', of.item.at)} of={of} named={named} />)}</Rows>
      </Section>}
      {day.unsettled.length > 0 && <Section title={t('unsettled')} count={day.unsettled.length}>
        <Rows>{day.unsettled.map(of => <UnsettledRow key={rowId(of.item.kind, of.item.at)} of={of} named={named} />)}</Rows>
      </Section>}
    </>
  )
}

/** What holds an agent up stands first whatever its project; a long rest is grouped. */
function WaitingList({ rows, named }: { rows: Day['waiting']; named: boolean }) {
  const list = (some: Day['waiting'], withProject: boolean) =>
    <Rows>{some.map(of => <WaitingRow key={rowId(of.item.kind, of.item.at)} of={of} named={withProject} />)}</Rows>
  if (!named || rows.length <= TOGETHER) return list(rows, named)
  const blocking = rows.filter(({ item }) => item.blocks_agent)
  const groups = new Map<ProjectStanding, Day['waiting']>()
  for (const of of rows) if (!of.item.blocks_agent) groups.set(of.project, [...groups.get(of.project) ?? [], of])
  return (
    <div className="space-y-4">
      {blocking.length > 0 && list(blocking, true)}
      {[...groups].map(([project, some]) => (
        <section key={project.project_id} aria-label={projectName(project)} className="space-y-1.5">
          <h3 dir="auto" className="w-fit max-w-full truncate text-xs font-medium text-muted-foreground">{projectName(project)}</h3>
          {list(some, false)}
        </section>
      ))}
    </div>
  )
}
