// One job: the report of the whole project, and the person's choice.
import { CircleAlert, CircleCheck } from 'lucide-react'
import { useState } from 'react'
import type { Intake, IntakeReport } from '@/api/intake'
import type { Project } from '@/api/projects'
import { Button } from '@/components/ui/button'
import { Section } from '../home/section'
import { Recording } from './after'
import { Areas } from './areas'
import { Choice } from './choice'
import { Places } from './places'
import { Candidates } from './structures'
import { CHOSEN } from './words'

export function Report({ project, view, report }: { project: Project; view: Intake; report: IntakeReport }) {
  const [changing, setChanging] = useState(false)
  const choosing = view.choice === null || changing
  return <div className="space-y-8">
    {view.choice !== null && <>
      <Recording project={project} view={view} />
      <p className="flex flex-wrap items-center gap-2 text-sm">
        You chose <strong className="font-semibold">{CHOSEN[view.choice].toLowerCase()}</strong>.
        {view.state === 'recording' && <Button size="sm" variant="ghost" aria-expanded={changing} onClick={() => setChanging(!changing)}>Change</Button>}
      </p>
    </>}
    <div className="grid gap-6 md:grid-cols-2">
      <Section title="What it is"><p dir="auto" className="whitespace-pre-wrap text-sm leading-6">{report.what_it_is}</p></Section>
      <Section title="How it is divided"><p dir="auto" className="whitespace-pre-wrap text-sm leading-6">{report.how_it_is_divided}</p></Section>
    </div>
    <div className="grid items-start gap-6 md:grid-cols-2">
      <Section title="What is good">
        <ul className="space-y-2">{report.good.map((text, i) => <li key={i} className="flex gap-2 text-sm">
          <CircleCheck aria-label="Good" className="mt-0.5 size-4 shrink-0 text-success" /><span dir="auto" className="min-w-0 flex-1">{text}</span>
        </li>)}</ul>
      </Section>
      <Section title="What is wrong" count={report.wrong.length}>
        <ul className="space-y-3">{report.wrong.map((finding, i) => <li key={i} className="flex gap-2 text-sm">
          <CircleAlert aria-label="Problem" className="mt-0.5 size-4 shrink-0 text-warning" />
          <div className="min-w-0 flex-1 space-y-1.5"><p dir="auto">{finding.what}</p><Places at={finding.examples} /></div>
        </li>)}</ul>
      </Section>
    </div>
    {report.candidates.length > 0 && <Section title="Structures compared"><Candidates report={report} /></Section>}
    {choosing && <Section title="What should happen with the structure?">
      <Choice projectId={project.id} view={view} report={report} done={() => setChanging(false)} />
    </Section>}
    {view.areas.length > 0 && <Section title="Area by area" count={view.areas.length}><Areas projectId={project.id} areas={view.areas} /></Section>}
  </div>
}
