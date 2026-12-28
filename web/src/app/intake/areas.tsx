// One job: the areas as they are read: each with its state, its reader's conversation and its report.
import { tr } from '@/i18n'
import { Link } from '@tanstack/react-router'
import { cn } from 'cn'
import { ChevronRight, CircleAlert, CircleCheck, CircleDashed, LoaderCircle } from 'lucide-react'
import { useState, type ReactNode } from 'react'
import type { IntakeArea } from '@/api/intake'
import { Rows } from '../home/section'
import { Places } from './places'

const STATES = {
  waiting: { label: tr('intake.waiting'), Icon: CircleDashed, className: 'text-faint-foreground' },
  reading: { label: tr('intake.reading'), Icon: LoaderCircle, className: 'text-accent-line motion-safe:animate-spin' },
  read: { label: tr('intake.read'), Icon: CircleCheck, className: 'text-success' },
  failed: { label: tr('intake.failed'), Icon: CircleAlert, className: 'text-destructive' },
} as const

export function Areas({ projectId, areas }: { projectId: string; areas: readonly IntakeArea[] }) {
  return <Rows>{areas.map(area => <Area key={area.number} projectId={projectId} area={area} />)}</Rows>
}

function Area({ projectId, area }: { projectId: string; area: IntakeArea }) {
  const [open, setOpen] = useState(false)
  const { label, Icon, className } = STATES[area.state]
  const report = area.report
  const head = <>
    <Icon aria-hidden className={cn('mt-0.5 size-4 shrink-0', className)} />
    <span className="min-w-0 flex-1">
      <span dir="auto" className="block text-sm font-medium">{area.title}</span>
      <span className="block truncate text-xs text-muted-foreground">
        {label} · {tr('intake.files', { count: area.files })} · <bdi dir="ltr" className="font-mono text-2xs">{area.paths.join(', ')}</bdi>
      </span>
    </span>
    {report && <ChevronRight aria-hidden className={cn('mt-1 size-4 shrink-0 text-faint-foreground transition-transform rtl:rotate-180', open && 'rotate-90 rtl:rotate-90')} />}
  </>
  return <li>
    <div className="flex items-center gap-1 pe-3">
      {report
        ? <button type="button" aria-expanded={open} onClick={() => setOpen(!open)}
          className="flex min-w-0 flex-1 items-start gap-3 px-4 py-3 text-start outline-none hover:bg-muted/70 focus-visible:bg-muted">{head}</button>
        : <div className="flex min-w-0 flex-1 items-start gap-3 px-4 py-3">{head}</div>}
      {area.thread_id !== null && <Link to="/projects/$projectId/threads/$threadId" params={{ projectId, threadId: area.thread_id }}
        aria-label={tr('intake.readerOf', { area: area.title })}
        className="shrink-0 rounded-md px-2 py-1 text-xs font-medium text-accent-line outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring/50">
        {tr('intake.reader')}
      </Link>}
    </div>
    {area.reason !== null && <p dir="auto" className={cn('px-4 pb-3 ps-11 text-xs', area.state === 'failed' ? 'text-destructive' : 'text-muted-foreground')}>{area.reason}</p>}
    {open && report && <div className="space-y-3 border-t border-border/70 bg-muted/20 px-4 py-3 ps-11 text-sm">
      <p dir="auto">{report.purpose}</p>
      <Found title={tr('intake.flows')} items={report.flows} of={flow => <>
        <p dir="auto" className="font-medium">{flow.name}{!flow.works && <span className="ms-2 text-xs text-warning">{tr('intake.stopsHalfWay')}</span>}</p>
        <ol className="list-decimal ps-5 text-muted-foreground">{flow.steps.map((step, i) => <li key={i} dir="auto">{step}</li>)}</ol>
        <Places at={flow.at} />
      </>} />
      <Found title={tr('intake.tables')} items={report.tables} of={named => <Named {...named} />} />
      <Found title={tr('intake.screens')} items={report.screens} of={named => <Named {...named} />} />
      <Found title={tr('intake.technologies')} items={report.technologies} of={tech => <p dir="auto"><span className="font-medium">{tech.name}{tech.version === null ? '' : ` ${tech.version}`}</span> <span className="text-muted-foreground">{tech.used_for}</span></p>} />
      <Found title={tr('intake.decisionsTheCodeKeeps')} items={report.decisions} of={text => <p dir="auto">{text}</p>} />
      <Found title={tr('intake.tested')} items={report.tested} of={text => <p dir="auto">{text}</p>} />
      <Found title={tr('intake.notTested')} items={report.untested} of={text => <p dir="auto">{text}</p>} />
      <Found title={tr('intake.risks')} items={report.risks} of={risk => <><p dir="auto">{risk.what}</p><Places at={risk.examples} /></>} />
    </div>}
  </li>
}

function Named({ name, what, at }: { name: string; what: string; at: string }) {
  return <div className="space-y-1"><p dir="auto"><span className="font-medium">{name}</span> <span className="text-muted-foreground">{what}</span></p><Places at={[at]} /></div>
}

function Found<T>({ title, items, of }: { title: string; items: readonly T[]; of: (item: T) => ReactNode }) {
  if (items.length === 0) return null
  return <div className="space-y-1.5">
    <h4 className="text-xs font-semibold text-muted-foreground">{title}</h4>
    <ul className="space-y-2">{items.map((item, i) => <li key={i} className="space-y-1">{of(item)}</li>)}</ul>
  </div>
}
