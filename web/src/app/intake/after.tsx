// One job: what follows the choice: what is being recorded, what waits for approval, and how much
// of the code is still not in order.
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { waitingQuery } from '@/api/design'
import type { Intake } from '@/api/intake'
import type { Project } from '@/api/projects'
import { buttonVariants } from '@/components/ui/button'
import { WaitingRow } from '../home/rows'
import { Rows } from '../home/section'
import { many } from './words'

/** Core's counts of what still goes against the chosen structure: the numbers that fall. */
export function Left({ left }: { left: NonNullable<Intake['left']> }) {
  const outside = left.files - left.placed
  return <dl className="grid grid-cols-2 gap-3">
    {[
      { value: left.violations, label: left.violations === 1 ? 'import still breaks the structure' : 'imports still break the structure' },
      { value: outside, label: `of ${many(left.files, 'file')} are in no layer yet` },
    ].map(item => <div key={item.label} className="flex flex-col-reverse justify-end rounded-xl border border-border bg-card p-3">
      <dt className="text-xs text-muted-foreground">{item.label}</dt>
      <dd className={`text-2xl font-semibold tabular-nums ${item.value > 0 ? 'text-warning' : 'text-success'}`}>{item.value}</dd>
    </div>)}
  </dl>
}

export function Recording({ project, view }: { project: Project; view: Intake }) {
  const waiting = useQuery(waitingQuery(project.id)).data?.items ?? []
  return <section aria-label="Recording" className="surface-panel space-y-3 rounded-2xl border border-accent-line/35 p-4">
    <div className="flex flex-wrap items-start gap-3">
      <div className="min-w-0 flex-1 basis-60 space-y-1">
        <h2 className="text-base font-semibold">{view.state === 'done' ? 'The project is taken in' : 'The Planner is writing down what was read'}</h2>
        {view.state !== 'done' && <p className="text-sm text-muted-foreground">The vision, the project map, technologies, tables, screens, flows, decisions, the commands, and what already works. You approve each.</p>}
      </div>
      {view.thread_id !== null
        ? <Link to="/projects/$projectId/threads/$threadId" params={{ projectId: project.id, threadId: view.thread_id }} className={buttonVariants({ variant: 'outline' })}>Open the Planner</Link>
        : <Link to="/projects/$projectId/new" params={{ projectId: project.id }} className={buttonVariants({ variant: 'outline' })}>Talk to the Planner</Link>}
    </div>
    {waiting.length > 0 && <div className="space-y-2">
      <h3 className="text-sm font-semibold">Waiting for your approval</h3>
      <Rows>{waiting.map(item => <WaitingRow key={`${item.kind}:${item.id}`} of={{ project, item }} />)}</Rows>
    </div>}
    {view.left !== null && <Left left={view.left} />}
  </section>
}
