// What the analysis chose and wrote: technologies with what they were chosen over, and the
// business flows as steps.
import { Check, CircleCheck, Flag, TriangleAlert, User } from 'lucide-react'
import type { ReactNode } from 'react'
import type { AnalysisElement, ApprovalItem } from '@/api/design'
import { Button } from '@/components/ui/button'
import { Nothing, Section } from '../home/section'
import { directionOf } from '../text-direction'
import { useMessages } from '@/i18n'
import { designMessages } from '../design-messages'

export interface Act { busy: boolean; approve: (items: ApprovalItem[]) => void }

function ApproveElement({ element, busy, approve }: { element: AnalysisElement } & Act) {
  const t = useMessages(designMessages)
  if (element.approved_at != null) {
    return <span className="inline-flex shrink-0 items-center gap-1 text-xs text-success"><CircleCheck aria-hidden className="size-3.5" />{t('elementApproved')}</span>
  }
  return (
    <Button size="sm" variant="outline" disabled={busy} aria-label={t('approveNamed', { name: element.content.name })}
      onClick={() => approve([{ kind: 'element', id: element.id, revision: element.revision }])}>
      <Check aria-hidden />{t('approveElement')}
    </Button>
  )
}

export function Technologies({ elements, ...act }: { elements: AnalysisElement[] } & Act) {
  const t = useMessages(designMessages)
  const found = elements.flatMap(element => element.content.kind === 'technology' ? [{ element, tech: element.content }] : [])
  return (
    <div id="technologies" className="scroll-mt-4">
      <Section title={t('areaTechnologies')} count={found.length}>
        {found.length === 0 && <Nothing>{t('noTechnologies')}</Nothing>}
        <ul className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
          {found.map(({ element, tech }) => (
            <li key={element.id} className="flex flex-col gap-3 rounded-xl border border-border bg-card p-4">
              <div>
                <p className="text-2xs font-medium tracking-wide text-muted-foreground uppercase rtl:tracking-normal">{tech.role}</p>
                <p dir="auto" className="mt-0.5 text-base font-semibold">
                  {tech.link != null && /^https?:\/\//.test(tech.link)
                    ? <a href={tech.link} target="_blank" rel="noreferrer" className="hover:underline">{tech.name}</a>
                    : tech.name}
                  {tech.version != null && <span className="ms-1.5 font-mono text-xs font-normal text-muted-foreground">{tech.version}</span>}
                </p>
              </div>
              <p dir="auto" className="flex-1 text-sm text-muted-foreground">{tech.why || tech.purpose}</p>
              {(tech.alternatives ?? []).length > 0 && (
                <details className="text-xs">
                  <summary className="cursor-pointer text-muted-foreground hover:text-foreground">
                    {t('chosenOver', { names: (tech.alternatives ?? []).map(other => other.name).join(', ') })}
                  </summary>
                  <ul className="mt-2 space-y-1.5 border-s border-border ps-3">
                    {(tech.alternatives ?? []).map(other => (
                      <li key={other.name} dir="auto"><span className="font-medium">{other.name}</span>
                        <span className="text-muted-foreground">: {other.why_not}</span></li>
                    ))}
                  </ul>
                </details>
              )}
              <div className="flex min-h-7 items-center justify-between gap-2 border-t border-border/70 pt-3">
                <span className="text-2xs text-faint-foreground">{tech.licence}</span>
                <ApproveElement element={element} {...act} />
              </div>
            </li>
          ))}
        </ul>
      </Section>
    </div>
  )
}

export function Flows({ elements, names, ...act }: { elements: AnalysisElement[]; names: (id: string) => string } & Act) {
  const t = useMessages(designMessages)
  const found = elements.flatMap(element => element.content.kind === 'flow' ? [{ element, flow: element.content }] : [])
  const list = (ids: string[] | undefined) => (ids ?? []).map(names)
  return (
    <div id="flows" className="scroll-mt-4">
      <Section title={t('areaFlows')} count={found.length}>
        {found.length === 0 && <Nothing>{t('noFlows')}</Nothing>}
        <ul className="space-y-3">
          {found.map(({ element, flow }) => {
            const rules = flow.rules ?? []
            const errors = flow.errors ?? []
            const touches = ([['areaScreens', list(flow.screens)], ['flowReads', list(flow.reads)], ['flowWrites', list(flow.writes)]] as const)
              .filter(([, items]) => items.length > 0)
            return (
              <li key={element.id} dir={directionOf(flow.name)} className="overflow-hidden rounded-xl border border-border bg-card">
                <header className="flex items-start gap-3 border-b border-border/70 px-4 py-3">
                  <div className="min-w-0 flex-1">
                    <h3 dir="auto" className="text-sm font-semibold">{flow.name}</h3>
                    <p className="mt-0.5 flex items-start gap-1.5 text-xs text-muted-foreground">
                      <User aria-hidden className="mt-0.5 size-3.5 shrink-0" />
                      <span dir="auto">{flow.actor}: {flow.trigger}</span>
                    </p>
                  </div>
                  <ApproveElement element={element} {...act} />
                </header>
                <div className="grid gap-x-8 gap-y-5 p-4 md:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
                  <ol aria-label={t('flowSteps')}>
                    {flow.steps.map((step, index) => (
                      <li key={index} dir="auto" className="relative flex gap-3 pb-3 text-sm last:pb-0">
                        {index < flow.steps.length - 1 && <span aria-hidden className="absolute start-3 top-6 bottom-0 w-px bg-border" />}
                        <span className="grid size-6 shrink-0 place-items-center rounded-full bg-accent text-2xs font-semibold text-accent-foreground tabular-nums">{index + 1}</span>
                        <span className="pt-0.5">{step}</span>
                      </li>
                    ))}
                  </ol>
                  <div className="space-y-4">
                    {rules.length > 0 && (
                      <Named title={t('flowRules')}>
                        {rules.map(rule => <li key={rule} dir="auto" className="flex gap-2"><Check aria-hidden className="mt-0.5 size-3.5 shrink-0 text-success" />{rule}</li>)}
                      </Named>
                    )}
                    {errors.length > 0 && (
                      <Named title={t('flowErrors')}>
                        {errors.map(error => (
                          <li key={error.when} dir="auto" className="flex gap-2">
                            <TriangleAlert aria-hidden className="mt-0.5 size-3.5 shrink-0 text-warning" />
                            <span><span className="font-medium">{error.when}</span><span className="block text-muted-foreground">{error.then}</span></span>
                          </li>
                        ))}
                      </Named>
                    )}
                  </div>
                </div>
                {(touches.length > 0 || (flow.result ?? '') !== '') && (
                  <footer className="space-y-2 border-t border-border/70 bg-muted/40 px-4 py-3 text-xs">
                    {(flow.result ?? '') !== '' && (
                      <p className="flex items-start gap-1.5 font-medium"><Flag aria-hidden className="mt-0.5 size-3.5 shrink-0 text-success" /><span dir="auto">{flow.result}</span></p>
                    )}
                    {touches.length > 0 && (
                      <dl className="flex flex-wrap gap-x-5 gap-y-1.5">
                        {touches.map(([term, items]) => (
                          <div key={term} className="flex flex-wrap items-center gap-1.5">
                            <dt className="text-muted-foreground">{t(term)}</dt>
                            {items.map(item => <dd key={item} className="rounded-md border border-border bg-card px-1.5 py-0.5"><bdi>{item}</bdi></dd>)}
                          </div>
                        ))}
                      </dl>
                    )}
                  </footer>
                )}
              </li>
            )
          })}
        </ul>
      </Section>
    </div>
  )
}

function Named({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div>
      <p className="mb-1.5 text-xs font-medium text-muted-foreground">{title}</p>
      <ul className="space-y-1.5 text-sm">{children}</ul>
    </div>
  )
}
