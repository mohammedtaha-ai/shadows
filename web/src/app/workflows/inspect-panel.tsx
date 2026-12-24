import { taskLabel } from '@/api/task-label'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { Circle, FileCode2, FilePenLine, X } from 'lucide-react'
import type { ReactNode } from 'react'
import type { Plan, PlanTask } from '@/api/workflows'
import { elementsQuery, type ElementPin } from '@/api/project-state'
import { Button } from '@/components/ui/button'
import { Planned } from '@/components/ui/planned'
import { useMessages } from '@/i18n'
import { parentName } from './linked-layout'
import { workflowsMessages } from './messages'
import { BindingEditor } from '@/app/agreements'

export function InspectPanel({
  plan,
  task,
  onClose,
}: {
  plan: Plan
  task: PlanTask
  onClose: () => void
}) {
  const t = useMessages(workflowsMessages)
  const waits = plan.links.filter((l) => l.task === task.number && l.kind === 'completes_after')
  const pins = task.contract?.elements ?? []
  const elements = useQuery({ ...elementsQuery(plan.project_id), enabled: pins.length > 0 })
  const waitingFor = (item: number) =>
    waits.filter((l) => l.waiting_items?.includes(item)).map((l) => parentName(l.after, plan.linked_tasks))

  return (
    <aside
      aria-label={taskLabel(task.number)}
      className="flex w-80 shrink-0 flex-col overflow-y-auto border-s border-border bg-sidebar/95 px-4 py-3 text-sm shadow-lg backdrop-blur-xl"
    >
      <header className="mb-3 flex items-start justify-between gap-2 border-b border-border/50 pb-2.5">
        <div className="min-w-0">
          <span
            dir="auto"
            className="inline-block rounded bg-accent-line/15 px-1.5 py-0.5 font-mono text-2xs font-semibold text-accent-line"
          >
            {taskLabel(task.number)}
          </span>
          <h2 dir="auto" className="mt-1 font-semibold leading-snug">
            {task.title}
          </h2>
        </div>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={t('close')}
          onClick={onClose}
          className="rounded-full hover:bg-sidebar-accent"
        >
          <X className="size-4" />
        </Button>
      </header>
      <Link
        to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task"
        params={{ projectId: plan.project_id, workflowId: plan.id, version: String(plan.version), task: String(task.number) }}
        className="mb-3 inline-block text-xs text-accent-line hover:underline"
      >
        {t('openTask')}
      </Link>
      <Section name={t('goal')}>
        <p dir="auto" className="text-muted-foreground leading-relaxed">
          {task.goal}
        </p>
      </Section>
      <BindingEditor key={`${plan.id}:${task.number}`} plan={plan} task={task.number} />
      <Section name={t('reads')} badge={task.reads.length}>
        <Paths paths={task.reads} kind="read" />
      </Section>
      <Section name={t('writes')} badge={task.writes.length}>
        <Paths paths={task.writes} kind="write" />
      </Section>
      {pins.length > 0 && (
        <Section name={t('tablesAndScreens')} badge={pins.length}>
          <ul className="space-y-1.5">
            {pins.map((pin, index) => (
              <li key={`${pin.id}:${index}`} dir="auto" className="text-xs text-secondary-foreground">
                {pinLine(pin, elements.data?.find((view) => view.element.id === pin.id)?.element.content.name)}
              </li>
            ))}
          </ul>
        </Section>
      )}
      <Section name={t('acceptance')} badge={task.acceptance.length}>
        {task.acceptance.length > 0 && (
          <Planned
            title={t('acceptanceProgress')}
            reason={t('acceptanceReason')}
            className="mb-2.5"
          >
            <div className="h-1.5 w-full rounded-full bg-muted ring-1 ring-accent-line/20" />
          </Planned>
        )}
        <ol className="space-y-1.5">
          {task.acceptance.map((item) => {
            const after = waitingFor(item.number)
            return (
              <li
                key={item.number}
                className="flex gap-2.5 rounded-xl border border-accent-line/20 bg-card/60 p-2.5"
              >
                <Circle aria-hidden className="mt-0.5 size-3.5 shrink-0 text-accent-line/60" />
                <span
                  dir="auto"
                  className="shrink-0 font-mono text-xs text-faint-foreground mt-0.5"
                >
                  {item.number}.
                </span>
                <span className="min-w-0">
                  <span dir="auto" className="block text-xs leading-relaxed text-foreground">
                    {item.text}
                  </span>
                  {after.length > 0 && (
                    <span dir="auto" className="mt-1 block text-2xs text-warning italic">
                      {t('waitsForNames', { names: after.join(', ') })}
                    </span>
                  )}
                </span>
              </li>
            )
          })}
        </ol>
      </Section>
    </aside>
  )
}

function pinLine(pin: ElementPin, name: string | undefined): string {
  return `${pin.id} r${pin.revision}${name ? ` · ${name}` : ''} · ${pin.action} · ${pin.file}${pin.symbol_id ? ` · ${pin.symbol_id}` : ''}`
}

function Section({ name, badge, children }: { name: string; badge?: number; children: ReactNode }) {
  return (
    <section className="mb-4">
      <div className="mb-1.5 flex items-center justify-between">
        <h3 className="text-2xs font-semibold tracking-wider text-faint-foreground uppercase">{name}</h3>
        {badge !== undefined && (
          <span className="rounded bg-accent-line/15 px-1.5 py-0.5 font-mono text-2xs text-accent-line">{badge}</span>
        )}
      </div>
      {children}
    </section>
  )
}

function Paths({ paths, kind }: { paths: string[]; kind: 'read' | 'write' }) {
  const t = useMessages(workflowsMessages)
  if (paths.length === 0) return <p className="text-xs text-faint-foreground">{t('none')}</p>
  const Icon = kind === 'read' ? FileCode2 : FilePenLine
  return (
    <ul className="space-y-1.5">
      {paths.map((p) => (
        <li
          key={p}
          dir="ltr"
          className="flex items-center gap-1.5 truncate rounded-lg border border-accent-line/25 bg-accent-line/10 px-2 py-1 font-mono text-xs text-secondary-foreground"
          title={p}
        >
          <Icon aria-hidden className="size-3 shrink-0 opacity-75" />
          <span className="truncate">{p}</span>
        </li>
      ))}
    </ul>
  )
}
