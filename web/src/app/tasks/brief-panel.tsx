import { Rich, tr, word } from '@/i18n'
import { plainModel } from '@/api/model-groups'
import { taskLabel } from '@/api/task-label'
import { Link } from '@tanstack/react-router'
import { SkeletonContent } from '@/components/ui/skeleton'
// One job: an attempt's saved context drawn as Core recorded it, from the plan version the attempt began on.

import { useQuery } from '@tanstack/react-query'
import { attemptBriefQuery, contextNotRecorded, type AttemptBrief } from '@/api/runs'
import { ElementContent } from '../element-content'
import { ErrorLine } from '../error-line'
import { MockupReferences } from './mockup-references'

type TaskContract = NonNullable<AttemptBrief['context']['task']['contract']>
type ProducedOutput = NonNullable<TaskContract['produces']>[number]
type ContractUse = NonNullable<TaskContract['uses']>[number]
type ContractSource = ContractUse['source']
type SymbolWork = NonNullable<TaskContract['symbols']>[number]
type ResolvedContract = NonNullable<AttemptBrief['context']['contracts']>[number]
type PinnedDecision = NonNullable<AttemptBrief['context']['decisions']>[number]
type TaskPart = AttemptBrief['context']['parts'][number]

/** A decision the task follows, as the brief saved it: a superseded pin is an older revision, said plainly. */
function DecisionBlock({ decision }: { decision: PinnedDecision }) {
  return <li>
    <span dir="auto">{decision.id} v{decision.version} · {decision.title}</span>
    {decision.state === 'superseded' && <span className="text-muted-foreground"> {tr('tasks.supersededSince')}</span>}
    <p dir="auto" className="whitespace-pre-wrap break-words text-muted-foreground">{decision.decision}</p>
  </li>
}

function symbolText(symbol: SymbolWork): string {
  return tr('tasks.symbolIn', { kind: word(symbol.kind), name: symbol.name, path: symbol.path })
}

/**
 * Where a used output comes from: an existing path and symbol, or a task's output. The
 * producing task is named by its title when Core resolved one, otherwise by its number.
 */
function sourceText(source: ContractSource, producer?: string | null): string {
  if (source.kind === 'existing') return tr('tasks.existing', { source: `${source.path}${source.symbol !== undefined ? ` ${source.symbol}` : ''}` })
  return tr('tasks.outputOf', { output: source.output, producer: producer ?? taskLabel(source.target.task) })
}

/** A resolved use: its source, then the symbol or artifact its producer promises, when there is one. */
function resolved(contract: ResolvedContract): string {
  const promised = [
    contract.symbol != null ? symbolText(contract.symbol) : null,
    contract.artifact != null ? tr('tasks.artifact', { artifact: contract.artifact }) : null,
  ].filter((x) => x !== null)
  const source = sourceText(contract.reference, contract.producer_title)
  return promised.length === 0 ? source : `${source}: ${promised.join(', ')}`
}

type TaskPath = TaskPart['paths'][number]

/** Which way a part owns a path: its folder, or one of its layers. */
function viaText(via: TaskPath['via']): string {
  return via === 'Folder' ? tr('tasks.folderPart') : tr('tasks.layer', { layer: via.Layer })
}

/** One layout part: its title and folder, the task's paths it owns and how, then its rules. */
function PartBlock({ part }: { part: TaskPart }) {
  const { title, kind, folder, rules } = part.part
  return (
    <li>
      <span dir="auto" className="font-medium">{title}</span>
      <span className="text-muted-foreground">{kind != null && ` · ${kind}`} · {folder}</span>
      <ul className="list-[circle] ps-5">
        {part.paths.map((p, i) => <li key={i} dir="auto" className="break-words">{p.path} <span className="text-muted-foreground">({viaText(p.via)})</span></li>)}
      </ul>
      {rules.length > 0 && (
        <details>
          <summary className="cursor-pointer text-muted-foreground">{tr('tasks.rules', { count: rules.length })}</summary>
          <ul className="list-[circle] ps-5">
            {rules.map((r) => <li key={r.id} dir="auto" className="whitespace-pre-wrap break-words"><span className="text-muted-foreground">{r.id}</span> {r.text}</li>)}
          </ul>
        </details>
      )}
    </li>
  )
}

/** One planned output: its id, the symbol or file it names in the same contract, and the acceptance items that prove it. */
function produced(output: ProducedOutput, contract: TaskContract): string {
  const symbol = output.symbol_id == null ? undefined : contract.symbols?.find((s) => s.id === output.symbol_id)
  const what = symbol !== undefined
    ? symbolText(symbol)
    : output.symbol_id != null ? tr('tasks.symbol', { symbol: output.symbol_id }) : output.artifact ?? null
  const parts = [output.id]
  if (what !== null) parts.push(what)
  if (symbol !== undefined && output.artifact != null) parts.push(tr('tasks.artifact', { artifact: output.artifact }))
  const proof = output.acceptance !== undefined && output.acceptance.length > 0 ? ` ${tr('tasks.provesAcceptance', { items: output.acceptance.join(', ') })}` : ''
  return `${parts.join(': ')}${proof}`
}

/** One thing the task relies on: an existing path and symbol, or another task's output; then why. */
function used(use: ContractUse): string {
  return `${sourceText(use.source)}: ${use.purpose}`
}

function List({ label, items }: { label: string; items: readonly string[] | undefined }) {
  if (items === undefined || items.length === 0) return null
  return (
    <div>
      <p className="font-semibold">{label}</p>
      <ul className="list-disc ps-5">{items.map((item, i) => <li key={i} dir="auto" className="whitespace-pre-wrap break-words">{item}</li>)}</ul>
    </div>
  )
}

function Brief({ brief }: { brief: AttemptBrief }) {
  const { context, attempt } = brief
  const contract = context.task.contract
  return (
    <section aria-label={tr('tasks.attemptBrief')} className="space-y-2">
      <p>
        <Rich text="tasks.originalPlanVersionSaved" values={{ plan: context.plan.title, version: context.plan.version, captured_at: brief.captured_at }} parts={{ span: <span className="font-semibold" />, span2: <span dir="auto" /> }} />
      </p>
      <Link to="/projects/$projectId/new" params={{ projectId: attempt.project_id }} className="text-primary underline"
        search={{ role: 'ui_ux', workflow_id: attempt.workflow_id, version: attempt.version, task: attempt.task }}>{tr('tasks.designScreens')}</Link>
      <p dir="auto" className="whitespace-pre-wrap break-words">{context.task.goal}</p>
      <p className="text-muted-foreground">
        {tr('tasks.baseMapRevisionStandards', { model: plainModel(attempt.model), map_revision: context.map_revision, base: context.standards.base })}
        {context.standards.additions != null && ` ${tr('tasks.withAdditions', { additions: context.standards.additions })}`}
      </p>
      <p>
        <span className="font-semibold">{tr('tasks.attemptBeganFrom')} </span>
        {attempt.origin === 'checks' ? tr('tasks.returnedByChecks') : attempt.addition === null ? tr('tasks.start') : tr('tasks.thePlannersAddition')}
        {attempt.addition !== null && <span dir="auto" className="block whitespace-pre-wrap break-words">{attempt.addition}</span>}
      </p>
      <List label={tr('tasks.reads')} items={context.task.reads} />
      <List label={tr('tasks.writes')} items={context.task.writes} />
      <MockupReferences projectId={attempt.project_id} pins={contract?.mockups} />
      {contract != null && (
        <div aria-label={tr('tasks.originalContract')} className="space-y-1">
          <List label={tr('tasks.steps')} items={contract.steps} />
          <List label={tr('tasks.invariants')} items={contract.invariants} />
          <List label={tr('tasks.forbidden')} items={contract.forbidden} />
          <List label={tr('tasks.produces')} items={contract.produces?.map((o) => produced(o, contract))} />
          <List label={tr('tasks.uses')} items={contract.uses?.map(used)} />
          <List label={tr('tasks.checks')} items={contract.checks?.map((check) =>
            `${check.id}: ${check.run.join(' ')}${check.folder != null ? ` · ${tr('tasks.checkFolder', { folder: check.folder })}` : ''}${check.timeout_secs != null ? ` · ${tr('tasks.checkTimeout', { seconds: check.timeout_secs })}` : ''}${check.proves?.length ? ` · ${tr('tasks.checkAcceptance', { items: check.proves.join(', ') })}` : ''}`)} />
        </div>
      )}
      <List label={tr('tasks.resolvedContracts')} items={context.contracts?.map(resolved)} />
      {context.elements != null && context.elements.length > 0 && (
        <div aria-label={tr('tasks.pinnedElements')} className="space-y-2">
          <p className="font-semibold">{tr('tasks.tablesAndScreens')}</p>
          {context.elements.map((element) => (
            <div key={`${element.id}:${element.revision}`} className="space-y-1">
              <p dir="auto">{element.id} r{element.revision} · {word(element.content.kind)} {element.content.name}</p>
              <ElementContent element={element}
                names={(id) => context.elements?.find((other) => other.id === id)?.content.name} />
            </div>
          ))}
        </div>
      )}
      {context.decisions != null && context.decisions.length > 0 && (
        <div aria-label={tr('tasks.decisions')}>
          <p className="font-semibold">{tr('tasks.decisions')}</p>
          <ul className="list-disc ps-5">{context.decisions.map((d) => <DecisionBlock key={d.id + d.version} decision={d} />)}</ul>
        </div>
      )}
      <div aria-label={tr('tasks.originalLayout')} className="space-y-1">
        {context.parts.length > 0 && (
          <div>
            <p className="font-semibold">{tr('tasks.parts')}</p>
            <ul className="list-disc ps-5">{context.parts.map((part) => <PartBlock key={part.part.id} part={part} />)}</ul>
          </div>
        )}
        <List label={tr('tasks.unownedPaths')} items={context.unowned_paths} />
      </div>
      <div aria-label={tr('tasks.plannedConsumers')}>
        <p className="font-semibold">{tr('tasks.plannedConsumersOfTheOriginalVersion')}</p>
        {brief.consumers.length === 0 ? (
          <p className="text-muted-foreground">{tr('tasks.nonePlannedInThatVersion')}</p>
        ) : (
          <ul className="list-disc ps-5">
            {brief.consumers.map((c) => (
              <li key={`${c.task}:${c.use_index}`} dir="auto">
                {taskLabel(c.task)} {c.title}{c.output !== null && ` · ${tr('tasks.usesOutput', { output: c.output })}`}: {c.purpose}
              </li>
            ))}
          </ul>
        )}
        {brief.consumers_more && <p className="text-muted-foreground">{tr('tasks.theFirstConsumersOnlyMoreArePlanned')}</p>}
      </div>
    </section>
  )
}

/** The context one attempt received. An attempt from before contexts were saved says so and is not rebuilt. */
export function BriefPanel({ attemptId }: { attemptId: string }) {
  const brief = useQuery(attemptBriefQuery(attemptId))
  if (brief.data !== undefined) return <Brief brief={brief.data} />
  if (brief.error === null) return <SkeletonContent label={tr('tasks.readingTheBrief')} layout="detail" />
  if (contextNotRecorded(brief.error)) {
    return <p>{tr('tasks.thisAttemptBeganBeforeItsContextWas')}</p>
  }
  return <ErrorLine error={brief.error} />
}
