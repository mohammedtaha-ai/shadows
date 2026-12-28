// One job: the report of the whole project, and the person's choice.
import { Rich, tr } from '@/i18n'
import { CircleAlert, CircleCheck } from 'lucide-react'
import { useRef, useState } from 'react'
import type { Intake, IntakeReport } from '@/api/intake'
import type { Project } from '@/api/projects'
import { Button } from '@/components/ui/button'
import { Rows, Section } from '../home/section'
import { Recording } from './after'
import { Areas } from './areas'
import { Choice } from './choice'
import { Places } from './places'
import { Candidates } from './structures'
import { CHOSEN } from './words'

export function Report({ project, view, report }: { project: Project; view: Intake; report: IntakeReport }) {
  const [changing, setChanging] = useState(false)
  const choosing = view.choice === null || changing
  const choice = useRef<HTMLDivElement>(null)
  const top = useRef<HTMLDivElement>(null)
  return <div ref={top} className="space-y-8">
    {view.choice !== null && <>
      <Recording project={project} view={view} />
      <p className="flex flex-wrap items-center gap-2 text-sm">
        <span><Rich text="intake.youChose" values={{ toLowerCase: CHOSEN[view.choice].toLowerCase() }} parts={{ strong: <strong className="font-semibold" /> }} /></span>
        {view.state === 'recording' && <Button size="sm" variant="ghost" aria-expanded={changing} onClick={() => setChanging(!changing)}>{tr('intake.change')}</Button>}
      </p>
    </>}
    {view.choice === null && <div className="surface-panel flex flex-wrap items-center gap-3 rounded-2xl border border-accent-line/35 p-4">
      <p className="min-w-0 flex-1 basis-56 text-sm">{tr('intake.theReportIsReadyNothingIsPlanned')}</p>
      <Button onClick={() => choice.current?.scrollIntoView({ behavior: 'smooth', block: 'start' })}>{tr('intake.goToTheChoice')}</Button>
    </div>}
    <div className="grid gap-6 md:grid-cols-2">
      <Section title={tr('intake.whatItIs')}><p dir="auto" className="whitespace-pre-wrap text-sm leading-6">{report.what_it_is}</p></Section>
      <Section title={tr('intake.howItIsDivided')}><p dir="auto" className="whitespace-pre-wrap text-sm leading-6">{report.how_it_is_divided}</p></Section>
    </div>
    <Section title={tr('intake.whatIsGood')}>
      <ul className="grid gap-x-6 gap-y-2 md:grid-cols-2">{report.good.map((text, i) => <li key={i} className="flex gap-2 text-sm">
        <CircleCheck aria-label={tr('intake.good')} className="mt-0.5 size-4 shrink-0 text-success" /><span dir="auto" className="min-w-0 flex-1">{text}</span>
      </li>)}</ul>
    </Section>
    <Section title={tr('intake.whatIsWrong')} count={report.wrong.length}>
      <Rows>{report.wrong.map((finding, i) => <li key={i} className="flex gap-2 px-4 py-3 text-sm">
        <CircleAlert aria-label={tr('intake.problem')} className="mt-0.5 size-4 shrink-0 text-warning" />
        <div className="min-w-0 flex-1 space-y-1.5"><p dir="auto">{finding.what}</p><Places at={finding.examples} /></div>
      </li>)}</Rows>
    </Section>
    {report.candidates.length > 0 && <Section title={tr('intake.structuresCompared')}><Candidates report={report} /></Section>}
    {choosing && <div ref={choice}><Section title={tr('intake.whatShouldHappenWithTheStructure')}>
      <Choice projectId={project.id} view={view} report={report} done={() => {
        setChanging(false)
        // The answer is at the top: what is now being written down.
        requestAnimationFrame(() => top.current?.scrollIntoView({ block: 'start' }))
      }} />
    </Section></div>}
    {view.areas.length > 0 && <Section title={tr('intake.areaByArea')} count={view.areas.length}><Areas projectId={project.id} areas={view.areas} /></Section>}
  </div>
}
