import { taskLabel } from '@/api/task-label'
import { Link } from '@tanstack/react-router'
import { SkeletonContent } from '@/components/ui/skeleton'
// One job: an attempt's saved context drawn as Core recorded it, from the plan version the attempt began on.

import { useQuery } from '@tanstack/react-query'
import { useMessages } from '@/i18n'
import { attemptBriefQuery, contextNotRecorded, type AttemptBrief } from '@/api/runs'
import { ElementContent } from '../element-content'
import { ErrorLine } from '../error-line'
import { tasksMessages } from '../tasks-messages'
import { MockupReferences } from './mockup-references'

type T = (key: keyof typeof tasksMessages.en, values?: Record<string, string | number>) => string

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
  const t = useMessages(tasksMessages)
  return <li>
    <span dir="auto">{decision.id} v{decision.version} · {decision.title}</span>
    {decision.state === 'superseded' && <span className="text-muted-foreground">{t('briefSuperseded')}</span>}
    <p dir="auto" className="whitespace-pre-wrap break-words text-muted-foreground">{decision.decision}</p>
  </li>
}

function symbolText(symbol: SymbolWork, t: T): string {
  return t('symbolIn', { kind: symbol.kind, name: symbol.name, path: symbol.path })
}

/**
 * Where a used output comes from: an existing path and symbol, or a task's output. The
 * producing task is named by its title when Core resolved one, otherwise by its number.
 */
function sourceText(source: ContractSource, t: T, producer?: string | null): string {
  if (source.kind === 'existing') return t('sourceExisting', { target: `${source.path}${source.symbol !== undefined ? ` ${source.symbol}` : ''}` })
  return t('sourceOutput', { output: source.output, producer: producer ?? taskLabel(source.target.task) })
}

/** A resolved use: its source, then the symbol or artifact its producer promises, when there is one. */
function resolved(contract: ResolvedContract, t: T): string {
  const promised = [
    contract.symbol != null ? symbolText(contract.symbol, t) : null,
    contract.artifact != null ? t('artifactOf', { artifact: contract.artifact }) : null,
  ].filter((x) => x !== null)
  const source = sourceText(contract.reference, t, contract.producer_title)
  return promised.length === 0 ? source : `${source}: ${promised.join(', ')}`
}

type TaskPath = TaskPart['paths'][number]

/** Which way a part owns a path: its folder, or one of its layers. */
function viaText(via: TaskPath['via'], t: T): string {
  return via === 'Folder' ? t('viaFolder') : t('viaLayer', { layer: via.Layer })
}

/** One layout part: its title and folder, the task's paths it owns and how, then its rules. */
function PartBlock({ part }: { part: TaskPart }) {
  const t = useMessages(tasksMessages)
  const { title, kind, folder, rules } = part.part
  return (
    <li>
      <span dir="auto" className="font-medium">{title}</span>
      <span className="text-muted-foreground">{kind != null && ` · ${kind}`} · {folder}</span>
      <ul className="list-[circle] ps-5">
        {part.paths.map((p, i) => <li key={i} dir="auto" className="break-words">{p.path} <span className="text-muted-foreground">({viaText(p.via, t)})</span></li>)}
      </ul>
      {rules.length > 0 && (
        <details>
          <summary className="cursor-pointer text-muted-foreground">{t('rulesCount', { n: rules.length })}</summary>
          <ul className="list-[circle] ps-5">
            {rules.map((r) => <li key={r.id} dir="auto" className="whitespace-pre-wrap break-words"><span className="text-muted-foreground">{r.id}</span> {r.text}</li>)}
          </ul>
        </details>
      )}
    </li>
  )
}

/** One planned output: its id, the symbol or file it names in the same contract, and the acceptance items that prove it. */
function produced(output: ProducedOutput, contract: TaskContract, t: T): string {
  const symbol = output.symbol_id == null ? undefined : contract.symbols?.find((s) => s.id === output.symbol_id)
  const what = symbol !== undefined
    ? symbolText(symbol, t)
    : output.symbol_id != null ? t('symbolRef', { id: output.symbol_id }) : output.artifact ?? null
  const parts = [output.id]
  if (what !== null) parts.push(what)
  if (symbol !== undefined && output.artifact != null) parts.push(t('artifactOf', { artifact: output.artifact }))
  const proof = output.acceptance !== undefined && output.acceptance.length > 0 ? t('acceptanceProof', { items: output.acceptance.join(', ') }) : ''
  return `${parts.join(': ')}${proof}`
}

/** One thing the task relies on: an existing path and symbol, or another task's output; then why. */
function used(use: ContractUse, t: T): string {
  return `${sourceText(use.source, t)}: ${use.purpose}`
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
  const t = useMessages(tasksMessages)
  const kindWord = (kind: string) => kind === 'table' ? t('kindTable') : kind === 'screen' ? t('kindScreen') : kind
  const { context, attempt } = brief
  const contract = context.task.contract
  return (
    <section aria-label={t('briefLabel')} className="space-y-2">
      <p>
        <span className="font-semibold">{t('briefOriginalPlan')}</span>{' '}
        <span dir="auto">{context.plan.title}</span>{t('briefVersionSaved', { version: context.plan.version, at: brief.captured_at })}
      </p>
      <Link to="/projects/$projectId/new" params={{ projectId: attempt.project_id }} className="text-primary underline"
        search={{ role: 'ui_ux', workflow_id: attempt.workflow_id, version: attempt.version, task: attempt.task }}>{t('briefDesignScreens')}</Link>
      <p dir="auto" className="whitespace-pre-wrap break-words">{context.task.goal}</p>
      <p className="text-muted-foreground">
        {t('briefBase', { model: attempt.model, revision: context.map_revision, standards: context.standards.base })}
        {context.standards.additions != null && t('briefWithAdditions', { n: context.standards.additions })}
      </p>
      <p>
        <span className="font-semibold">{t('briefBegan')} </span>
        {attempt.origin === 'checks' ? t('briefReturned') : attempt.addition === null ? t('briefStart') : t('briefAddition')}
        {attempt.addition !== null && <span dir="auto" className="block whitespace-pre-wrap break-words">{attempt.addition}</span>}
      </p>
      <List label={t('listReads')} items={context.task.reads} />
      <List label={t('listWrites')} items={context.task.writes} />
      <MockupReferences projectId={attempt.project_id} pins={contract?.mockups} />
      {contract != null && (
        <div aria-label={t('briefOriginalContract')} className="space-y-1">
          <List label={t('listSteps')} items={contract.steps} />
          <List label={t('listInvariants')} items={contract.invariants} />
          <List label={t('listForbidden')} items={contract.forbidden} />
          <List label={t('listProduces')} items={contract.produces?.map((o) => produced(o, contract, t))} />
          <List label={t('listUses')} items={contract.uses?.map((use) => used(use, t))} />
          <List label={t('listChecks')} items={contract.checks?.map((check) =>
            `${check.id}: ${check.run.join(' ')}${check.folder != null ? t('checkLineFolder', { folder: check.folder }) : ''}${check.timeout_secs != null ? t('checkLineTimeout', { secs: check.timeout_secs }) : ''}${check.proves?.length ? t('checkLineAcceptance', { items: check.proves.join(', ') }) : ''}`)} />
        </div>
      )}
      <List label={t('listResolved')} items={context.contracts?.map((c) => resolved(c, t))} />
      {context.elements != null && context.elements.length > 0 && (
        <div aria-label={t('briefPinned')} className="space-y-2">
          <p className="font-semibold">{t('tablesAndScreens')}</p>
          {context.elements.map((element) => (
            <div key={`${element.id}:${element.revision}`} className="space-y-1">
              <p dir="auto">{element.id} r{element.revision} · {kindWord(element.content.kind)} {element.content.name}</p>
              <ElementContent element={element}
                names={(id) => context.elements?.find((other) => other.id === id)?.content.name} />
            </div>
          ))}
        </div>
      )}
      {context.decisions != null && context.decisions.length > 0 && (
        <div aria-label={t('briefDecisions')}>
          <p className="font-semibold">{t('briefDecisions')}</p>
          <ul className="list-disc ps-5">{context.decisions.map((d) => <DecisionBlock key={d.id + d.version} decision={d} />)}</ul>
        </div>
      )}
      <div aria-label={t('briefOriginalLayout')} className="space-y-1">
        {context.parts.length > 0 && (
          <div>
            <p className="font-semibold">{t('briefParts')}</p>
            <ul className="list-disc ps-5">{context.parts.map((part) => <PartBlock key={part.part.id} part={part} />)}</ul>
          </div>
        )}
        <List label={t('listUnowned')} items={context.unowned_paths} />
      </div>
      <div aria-label={t('briefConsumersLabel')}>
        <p className="font-semibold">{t('briefConsumers')}</p>
        {brief.consumers.length === 0 ? (
          <p className="text-muted-foreground">{t('briefNoConsumers')}</p>
        ) : (
          <ul className="list-disc ps-5">
            {brief.consumers.map((c) => (
              <li key={`${c.task}:${c.use_index}`}>
                {taskLabel(c.task)} <bdi>{c.title}</bdi>{c.output !== null && t('consumerUses', { output: c.output })}: <bdi>{c.purpose}</bdi>
              </li>
            ))}
          </ul>
        )}
        {brief.consumers_more && <p className="text-muted-foreground">{t('briefConsumersMore')}</p>}
      </div>
    </section>
  )
}

/** The context one attempt received. An attempt from before contexts were saved says so and is not rebuilt. */
export function BriefPanel({ attemptId }: { attemptId: string }) {
  const t = useMessages(tasksMessages)
  const brief = useQuery(attemptBriefQuery(attemptId))
  if (brief.data !== undefined) return <Brief brief={brief.data} />
  if (brief.error === null) return <SkeletonContent label={t('briefLoading')} layout="detail" />
  if (contextNotRecorded(brief.error)) {
    return <p>{t('briefNotRecorded')}</p>
  }
  return <ErrorLine error={brief.error} />
}
