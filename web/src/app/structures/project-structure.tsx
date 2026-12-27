// One job: a project's structure: which one, its picture with the project's own folders, a newer
// version, whether agents are refused or warned, and what breaks it.
import { structureName } from '@/app/structures/named'
import { tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { cn } from 'cn'
import { ArrowUpCircle } from 'lucide-react'
import { useState } from 'react'
import {
  placesQuery, projectStructureQuery, setProjectStructure, structureKeys, structureQuery, structuresQuery,
  type Enforce, type ProjectStructure,
} from '@/api/structures'
import { intakeQuery } from '@/api/intake'
import { Left } from '../intake/after'
import { Button } from '@/components/ui/button'
import { fieldClass } from '@/components/ui/input'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { Rows, Section } from '../home/section'
import { StructurePicture } from './picture'
import { useCommand } from './use-command'
import { Exceptions, Violations } from './violations'

const ENFORCE: { value: Enforce; title: string; about: string }[] = [
  { value: 'refuse', title: tr('structures.refuse'), about: tr('structures.anAgentsReportIsTurnedBackUntil') },
  { value: 'warn', title: tr('structures.warn'), about: tr('structures.theReportIsAcceptedAndYouAre') },
]

export function ProjectStructureView({ projectId }: { projectId: string }) {
  const chosen = useQuery(projectStructureQuery(projectId))
  return <>
    {chosen.isPending && <SkeletonContent label={tr('structures.loadingTheProjectsStructure')} layout="form" />}
    {chosen.error && <ErrorLine error={chosen.error} />}
    {chosen.data && <Chosen projectId={projectId} current={chosen.data} />}
  </>
}

function Chosen({ projectId, current }: { projectId: string; current: ProjectStructure }) {
  const detail = useQuery(structureQuery(current.structure.id, current.number))
  const places = useQuery(placesQuery(projectId))
  const left = useQuery(intakeQuery(projectId)).data?.left
  const [changing, setChanging] = useState(false)
  const set = useCommand((command_id, value: { structure_id: string; number: number; enforce: Enforce }) =>
    setProjectStructure(projectId, { command_id, ...value }), structureKeys.project(projectId), () => setChanging(false))
  const keep = { structure_id: current.structure.id, number: current.number, enforce: current.enforce }
  return <div className="space-y-8">
    {left && <Left left={left} />}
    <section aria-label={tr('structures.structureInUse')} className="space-y-3">
      <div className="flex flex-wrap items-center gap-3">
        <p className="text-base font-semibold"><Link to="/extensions/structures/$structureId" params={{ structureId: current.structure.id }} search={{ number: current.number }}
          className="hover:underline"><bdi>{current.structure.name}</bdi></Link> <span className="text-sm font-normal text-faint-foreground">v{current.number}</span></p>
        <Button size="sm" variant="outline" aria-expanded={changing} onClick={() => setChanging(!changing)}>{tr('structures.changeStructure')}</Button>
      </div>
      {changing && <Change current={current} busy={set.isPending} onUse={(structure_id, number) => set.mutate({ ...keep, structure_id, number })} />}
      {current.newer && <div role="status" className="flex flex-wrap items-start gap-3 rounded-xl border border-accent-line/40 bg-accent/20 p-4">
        <ArrowUpCircle aria-hidden className="size-5 shrink-0 text-accent-line" />
        <div className="min-w-0 flex-1 basis-60 text-sm">
          <p className="font-semibold">{tr('structures.versionExistsWhatChanges', { number: current.newer.number })}</p>
          <ul className="list-disc ps-5 text-muted-foreground">{current.newer.changes.map(change => <li key={change} dir="auto">{change}</li>)}</ul>
        </div>
        <Button size="sm" disabled={set.isPending} onClick={() => set.mutate({ ...keep, number: current.newer!.number })}>{tr('structures.moveToV', { number: current.newer.number })}</Button>
      </div>}
      {detail.isPending && <SkeletonContent label={tr('structures.loadingThePicture')} layout="form" />}
      {detail.error && <ErrorLine error={detail.error} />}
      {places.error && <ErrorLine error={places.error} />}
      {detail.data && <StructurePicture content={detail.data.content} folders={places.data} label={tr('structures.picture2', { structure: current.structure.name })} />}
    </section>
    <fieldset className="space-y-2">
      <legend className="mb-2 text-sm font-semibold">{tr('structures.whenAnAgentBreaksIt')}</legend>
      <div className="grid gap-2 sm:grid-cols-2">{ENFORCE.map(option => <label key={option.value}
        className={cn('flex cursor-pointer items-start gap-2.5 rounded-xl border p-3 text-sm', current.enforce === option.value ? 'border-accent-line/60 bg-accent/20' : 'border-border bg-card')}>
        <input type="radio" name="enforce" checked={current.enforce === option.value} disabled={set.isPending}
          onChange={() => set.mutate({ ...keep, enforce: option.value })} className="mt-1 accent-(--accent-line)" />
        <span><span className="block font-semibold">{option.title}</span><span className="text-xs text-muted-foreground">{option.about}</span></span>
      </label>)}</div>
    </fieldset>
    {set.error && <ErrorLine error={set.error} />}
    <Violations projectId={projectId} checkedAt={current.violations.checked_at} />
    <Exceptions projectId={projectId} />
    {detail.data && detail.data.content.rules.length > 0 && <Section title={tr('structures.rules')} count={detail.data.content.rules.length}>
      <Rows>{detail.data.content.rules.map(rule => <li key={rule.id} className="flex gap-3 px-4 py-3 text-sm">
        <span className="w-8 shrink-0 pt-0.5 font-mono text-2xs text-faint-foreground"><bdi>{rule.id}</bdi></span>
        <span dir="auto" className="min-w-0 flex-1">{rule.text}</span>
        <span className="shrink-0 text-xs text-muted-foreground max-sm:hidden"><bdi>{rule.parts.join(', ') || tr('structures.allParts')}</bdi></span>
      </li>)}</Rows>
    </Section>}
  </div>
}

function Change({ current, busy, onUse }: { current: ProjectStructure; busy: boolean; onUse: (id: string, number: number) => void }) {
  const list = useQuery(structuresQuery)
  const [id, setId] = useState(current.structure.id)
  const [picked, setNumber] = useState<number | undefined>(current.number)
  const own = current.structure.id
  // Once work has begun Core takes only this structure and copies of it.
  const options = list.data?.filter(item => item.id === own || (!item.archived && (!current.settled || item.made_from === own))) ?? []
  const latest = options.find(item => item.id === id)?.latest ?? current.latest
  const number = picked ?? latest
  return <div className="flex flex-wrap items-end gap-2 rounded-xl border border-border bg-card p-3">
    <label className="grid min-w-40 flex-1 gap-1 text-xs text-muted-foreground">{tr('structures.structure')}
      <select className={fieldClass} value={id} onChange={event => { setId(event.target.value); setNumber(undefined) }}>
        {options.map(item => <option key={item.id} value={item.id}>{structureName(item)}</option>)}
      </select></label>
    <label className="grid gap-1 text-xs text-muted-foreground">{tr('structures.version')}
      <select className={fieldClass} value={number} onChange={event => setNumber(Number(event.target.value))}>
        {Array.from({ length: latest }, (_, i) => latest - i).map(n => <option key={n} value={n}>v{n}</option>)}
      </select></label>
    <Button size="sm" disabled={busy || (id === current.structure.id && number === current.number)} onClick={() => onUse(id, number)}>{tr('structures.useIt')}</Button>
    <p className="basis-full text-xs text-muted-foreground">{current.settled
      ? tr('structures.workHasBegunSoTheProjectKeeps')
      : tr('structures.youCanChooseAnotherUntilTheFirst')}</p>
    {list.error && <ErrorLine error={list.error} />}
  </div>
}
