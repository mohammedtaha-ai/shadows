// One job: what another page says of the intake: the offer, or where it stands with the way to it.
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { ArrowRight, BookOpenText } from 'lucide-react'
import { intakeQuery, type Intake } from '@/api/intake'
import { rowClass, Rows } from '../home/section'
import { Left } from './after'
import { IntakeOffer } from './offer'
import { many, read } from './words'

function said(view: Intake): string | null {
  switch (view.state) {
    case 'reading': return `Reading your project: ${read(view)} of ${many(view.areas.length, 'area')} read`
    case 'stopped': return `Reading is stopped at ${read(view)} of ${many(view.areas.length, 'area')}`
    case 'report': return 'Your project is read. The Planner is writing the report'
    case 'choice': return 'The report is ready: choose what happens with the structure'
    case 'recording': return 'Writing down what was read'
    case 'skipped': return 'The existing code was not read'
    default: return null
  }
}

export function IntakeStatus({ projectId }: { projectId: string }) {
  const view = useQuery(intakeQuery(projectId)).data
  if (view === undefined) return null
  if (view.state === 'offered') return <IntakeOffer key={projectId} projectId={projectId} view={view} />
  const text = said(view)
  if (text === null) return view.left === null ? null : <Left left={view.left} />
  return <Rows><li>
    <Link to="/projects/$projectId/intake" params={{ projectId }} className={rowClass}>
      <BookOpenText aria-hidden className="size-4 shrink-0 text-accent-line" />
      <span className="min-w-0 flex-1 text-sm font-medium">{text}</span>
      <ArrowRight aria-hidden className="size-4 shrink-0 text-faint-foreground rtl:rotate-180" />
    </Link>
  </li></Rows>
}
