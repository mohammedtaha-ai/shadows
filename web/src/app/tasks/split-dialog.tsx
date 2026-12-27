import { tr } from '@/i18n'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Minus, Plus, X } from 'lucide-react'
import { useRef, useState } from 'react'
import { attemptFor, type Attempt as Command } from '@/api/command-id'
import { type SplitPart, type SplitProposal, invalidateRuns, splitProposalQuery, splitTask } from '@/api/runs'
import { taskLabel } from '@/api/task-label'
import { type Plan, type PlanTask, invalidateWorkflows, savePlanAnswer } from '@/api/workflows'
import { Button } from '@/components/ui/button'
import { DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'

type Kind = 'acceptance' | 'files' | 'symbols' | 'checks'
/** One thing of the task's contract, which is in one part or stays with the closing step. */
interface Piece { kind: Kind; id: string | number; text: string }
type Draft = Required<SplitPart>

const BY: Record<SplitProposal['by'], string> = {
  phases: tr('tasks.byPhases'), files: tr('tasks.byFiles'), symbols: tr('tasks.bySymbols'), acceptance: tr('tasks.byAcceptance'),
}
const KIND: Record<Kind, string> = { acceptance: tr('tasks.pieceAcceptance'), files: tr('tasks.pieceFile'), symbols: tr('tasks.pieceSymbol'), checks: tr('tasks.pieceCheck') }

function pieces(task: PlanTask): Piece[] {
  const contract = task.contract
  return [
    ...task.acceptance.map(a => ({ kind: 'acceptance' as const, id: a.number, text: a.text })),
    ...(contract?.files ?? []).filter(f => f.action !== 'read').map(f => ({ kind: 'files' as const, id: f.path, text: f.path })),
    ...(contract?.symbols ?? []).map(s => ({ kind: 'symbols' as const, id: s.id, text: s.name })),
    ...(contract?.checks ?? []).map(c => ({ kind: 'checks' as const, id: c.id, text: c.run.join(' ') })),
  ]
}

const holds = (part: Draft, piece: Piece) => (part[piece.kind] as (string | number)[]).includes(piece.id)
const without = (part: Draft, piece: Piece): Draft => ({ ...part, [piece.kind]: (part[piece.kind] as (string | number)[]).filter(id => id !== piece.id) })
const holdsAny = (part: Draft) => part.acceptance.length + part.files.length + part.symbols.length + part.checks.length > 0
const draft = (part: SplitPart): Draft => ({ goal: '', acceptance: [], files: [], symbols: [], checks: [], needs: [], ...part })

/** Shadows' division of a task, for the person to adjust: how many parts, what each is called and holds, what it follows. */
export function SplitDialog({ plan, task, onDone }: { plan: Plan; task: PlanTask; onDone: () => void }) {
  const client = useQueryClient()
  const [count, setCount] = useState<number | null>(null)
  const proposal = useQuery({ ...splitProposalQuery(plan.id, plan.version, task.number, count), placeholderData: previous => previous })
  const [edited, setEdited] = useState<Draft[] | null>(null)
  const command = useRef<Command | null>(null)
  const save = useMutation({
    mutationFn: (parts: SplitPart[]) => {
      command.current = attemptFor(command.current, parts)
      return splitTask(plan.id, plan.version, task.number, command.current.commandId, parts)
    },
    onSuccess: async answer => { command.current = null; await savePlanAnswer(client, answer); onDone() },
    onSettled: () => { invalidateWorkflows(client); invalidateRuns(client) },
  })
  const parts = edited ?? proposal.data?.parts.map(draft) ?? []
  const held = task.part_of == null ? plan.splits?.find(s => s.task === task.number)?.parts.length ?? 0 : 0
  const all = pieces(task)
  const label = (at: number) => `${taskLabel(task.number)}.${held + at + 1}`

  const recount = (next: number) => { setEdited(null); setCount(next) }
  const change = (at: number, next: Partial<Draft>) => setEdited(parts.map((part, i) => i === at ? { ...part, ...next } : part))
  const move = (piece: Piece, to: number) => setEdited(parts.map((part, i) => {
    const rest = without(part, piece)
    return i === to ? { ...rest, [piece.kind]: [...rest[piece.kind], piece.id] } : rest
  }))
  const remove = (at: number) => setEdited(parts.filter((_, i) => i !== at).map(part => ({
    ...part, needs: part.needs.filter(n => n !== at + 1).map(n => n > at + 1 ? n - 1 : n),
  })))
  const complete = parts.length > 0 && parts.every(part => part.title.trim() !== '' && holdsAny(part))

  const rows = (list: Piece[], from: number) => <ul className="space-y-1">
    {list.map(piece => <li key={`${piece.kind}-${piece.id}`} className="flex items-center gap-2 text-xs">
      <span className="w-16 shrink-0 text-faint-foreground">{KIND[piece.kind]}</span>
      <span dir="auto" title={piece.text} className={`min-w-0 flex-1 truncate max-sm:break-all max-sm:whitespace-normal ${piece.kind === 'acceptance' ? '' : 'font-mono'}`}>{piece.text}</span>
      <select aria-label={tr('tasks.move', { pieceText: piece.text })} value={from} onChange={event => move(piece, Number(event.target.value))}
        className="shrink-0 rounded-md border border-input bg-input-background px-1 py-0.5 text-2xs text-muted-foreground">
        {parts.map((_, i) => <option key={i} value={i}>{label(i)}</option>)}
        <option value={-1}>{tr('tasks.closingStep')}</option>
      </select>
    </li>)}
  </ul>

  return <>
    <DialogHeader>
      <DialogTitle dir="auto" className="pe-8">{tr('tasks.split', { number: taskLabel(task.number), task: task.title })}</DialogTitle>
      <DialogDescription>
        {tr('tasks.everythingItPromisedStaysPromisedEachPiece')}
      </DialogDescription>
    </DialogHeader>
    {proposal.data === undefined && proposal.isPending && <SkeletonContent label={tr('tasks.dividingTheTask')} layout="detail" />}
    {proposal.error && <ErrorLine error={proposal.error} />}
    {proposal.data && <>
      <div className="flex items-center gap-2 text-sm">
        <Button size="icon-sm" variant="outline" aria-label={tr('tasks.fewerParts')} disabled={parts.length <= 1} onClick={() => recount(parts.length - 1)}><Minus aria-hidden /></Button>
        <span aria-live="polite" className="w-16 text-center">{tr('tasks.partCount', { count: parts.length })}</span>
        <Button size="icon-sm" variant="outline" aria-label={tr('tasks.moreParts')} disabled={edited !== null || parts.length >= proposal.data.most} onClick={() => recount(parts.length + 1)}><Plus aria-hidden /></Button>
        <span className="text-xs text-muted-foreground">{tr('tasks.divided', { BY: BY[proposal.data.by] })}{edited !== null && tr('tasks.thenChangedByYou')}</span>
        {edited !== null && <Button size="sm" variant="ghost" onClick={() => setEdited(null)}>{tr('tasks.undoMyChanges')}</Button>}
        <Button size="sm" variant="ghost" className="ms-auto" onClick={() => setEdited([...parts, draft({ title: '' })])}>{tr('tasks.addAPart')}</Button>
      </div>
      <div className="min-h-0 flex-1 space-y-3 overflow-y-auto pe-1">
        {parts.map((part, at) => <section key={at} aria-label={label(at)} className="rounded-xl border border-border bg-muted/40 p-3">
          <div className="mb-2 flex items-center gap-2">
            <span className="font-mono text-xs font-semibold text-accent-line">{label(at)}</span>
            <Input dir="auto" aria-label={tr('tasks.nameOf', { at: label(at) })} placeholder={tr('tasks.nameThisPart')} value={part.title} onChange={event => change(at, { title: event.target.value })} className="h-8" />
            <Button size="icon-sm" variant="ghost" aria-label={tr('tasks.remove', { at: label(at) })} disabled={parts.length === 1} onClick={() => remove(at)}><X aria-hidden /></Button>
          </div>
          {part.goal !== '' && <p dir="auto" className="mb-2 text-xs text-muted-foreground">{part.goal}</p>}
          {holdsAny(part) ? rows(all.filter(piece => holds(part, piece)), at)
            : <p className="text-xs text-warning">{tr('tasks.itHoldsNothingYetMoveSomethingHere')}</p>}
          {parts.length > 1 && <fieldset className="mt-2 flex flex-wrap items-center gap-3 text-2xs text-muted-foreground">
            <legend className="sr-only">{tr('tasks.startsAfter', { at: label(at) })}</legend>
            <span aria-hidden>{tr('tasks.startsAfter2')}</span>
            {parts.map((_, other) => other !== at && <label key={other} className="flex items-center gap-1">
              <input type="checkbox" checked={part.needs.includes(other + 1)} onChange={event => change(at, {
                needs: event.target.checked ? [...part.needs, other + 1] : part.needs.filter(n => n !== other + 1),
              })} />{label(other)}
            </label>)}
          </fieldset>}
        </section>)}
        <section aria-label={tr('tasks.closingStep')} className="rounded-xl border border-dashed border-border p-3">
          <h3 className="mb-1 text-xs font-semibold">{tr('tasks.closingStep2', { number: taskLabel(task.number) })}</h3>
          <p className="mb-2 text-xs text-muted-foreground">{tr('tasks.runsAfterItsPartsWithNothingLeft')}</p>
          {rows(all.filter(piece => !parts.some(part => holds(part, piece))), -1)}
        </section>
      </div>
      {save.error && <ErrorLine error={save.error} />}
      <DialogFooter>
        <Button type="button" variant="outline" onClick={onDone}>{tr('tasks.cancel')}</Button>
        <Button type="button" disabled={!complete || save.isPending || proposal.isFetching} onClick={() => save.mutate(parts)}>
          {tr('tasks.splitIntoParts', { count: parts.length })}
        </Button>
      </DialogFooter>
    </>}
  </>
}
