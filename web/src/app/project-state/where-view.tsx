// One job: ask Core where a topic is, and show its answer as Core ordered it.
import { tr, word } from '@/i18n'
import { taskLabel } from '@/api/task-label'
import { useQuery } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { useState } from 'react'
import {
  codeWhereQuery,
  type CodeFile,
  type FileEntry,
  type Live,
  type OneSymbol,
  type Owner,
  type Rank,
  type SymbolEntry,
  type UseLine,
} from '@/api/code-record'
import { ElementContent } from '@/app/element-content'
import { ErrorLine } from '@/app/error-line'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { StateBadge } from './state-badge'

const link = 'text-accent-line hover:underline'
const RANKS: Record<Rank, string> = { exact: tr('projectState.exactMatch'), path: tr('projectState.pathMatch'), part: tr('projectState.part'), words: tr('projectState.words') }

const ownerText = (owner: Owner) => `${owner.part_title}${owner.layer != null ? ` · ${owner.layer}` : ''}`

function LiveLine({ live }: { live: Live }) {
  if (live.state === 'confirmed') return <p>{tr('projectState.confirmedInTheCode')}</p>
  if (live.state === 'gap') return <p dir="auto">{tr('projectState.gap2', { why: live.why })}</p>
  if (live.state === 'unchecked') return <p dir="auto">{tr('projectState.unchecked2', { why: live.why })}</p>
  return null
}

/** The uses in Core's order, one heading per run of the same owner. */
function groupUses(uses: UseLine[]): { owner: Owner | null; lines: UseLine[] }[] {
  const groups: { owner: Owner | null; lines: UseLine[] }[] = []
  for (const use of uses) {
    const owner = use.owner ?? null
    const last = groups[groups.length - 1]
    if (last !== undefined && last.owner?.part_id === owner?.part_id && last.owner?.layer === owner?.layer) {
      last.lines.push(use)
    } else {
      groups.push({ owner, lines: [use] })
    }
  }
  return groups
}

function Uses({ symbol }: { symbol: Pick<SymbolEntry, 'uses_live' | 'uses' | 'uses_total' | 'uses_more'> }) {
  const { uses_live: live, uses, uses_total: total, uses_more: more } = symbol
  if (live.state === 'not_asked') return null
  if (live.state === 'failed' || live.state === 'skipped') {
    return <p dir="auto">{tr('projectState.usesNotChecked', { why: live.why })}</p>
  }
  if (live.state === 'answered' && uses.length === 0) return <p>{tr('projectState.noUses')}</p>
  return (
    <div className="space-y-1">
      {live.state === 'answered' && <p>{tr('projectState.uses', { count: total })}</p>}
      {groupUses(uses).map((group, index) => (
        <div key={index}>
          <p dir="auto" className="text-muted-foreground">
            {group.owner === null ? tr('projectState.noPart') : ownerText(group.owner)}
          </p>
          <ul>
            {group.lines.map((use, at) => (
              <li key={at} dir="auto" className="font-mono">{use.path}:{use.line}</li>
            ))}
          </ul>
        </div>
      ))}
      {more > 0 && <p>{live.state === 'truncated' ? tr('projectState.atLeastMore', { more }) : tr('projectState.more', { more })}</p>}
      {live.state === 'truncated' && <p dir="auto">{live.why}</p>}
    </div>
  )
}

function SymbolCard({ symbol }: { symbol: SymbolEntry }) {
  return (
    <li data-where-symbol={symbol.symbol_id} className="space-y-1 rounded-lg border border-border p-2">
      <p dir="auto" className="font-medium">{symbol.name} ({word(symbol.kind)})</p>
      <p>{tr('projectState.atDone', { at_done: symbol.at_done })}</p>
      <LiveLine live={symbol.live} />
      {symbol.line != null && <p>{tr('projectState.line', { line: symbol.line })}</p>}
      {symbol.inputs.length > 0 && (
        <ul aria-label={tr('projectState.inputs')}>
          {symbol.inputs.map((input, index) => (
            <li key={index} dir="auto">{input.name ?? ''}: {input.type_name} · {input.meaning}</li>
          ))}
        </ul>
      )}
      {symbol.returns != null && <p dir="auto">{tr('projectState.returns', { type_name: symbol.returns.type_name, meaning: symbol.returns.meaning })}</p>}
      {symbol.written_for === 'other_code' && <p className="text-muted-foreground">{tr('projectState.writtenForOtherCode')}</p>}
      {symbol.behavior.length > 0 && (
        <ul className="list-disc ps-4">
          {symbol.behavior.map((line, index) => <li key={index} dir="auto">{line}</li>)}
        </ul>
      )}
      <Uses symbol={symbol} />
    </li>
  )
}

function FileCard({ projectId, file }: { projectId: string; file: FileEntry }) {
  return (
    <article data-where-file={file.path} className="space-y-2 rounded-xl border border-border p-3 text-xs">
      <div className="flex flex-wrap items-center gap-2">
        <span dir="auto" className="font-mono text-sm">{file.path}</span>
        <span className="text-muted-foreground">{RANKS[file.rank]}</span>
      </div>
      {file.owner != null && <p dir="auto">{ownerText(file.owner)}</p>}
      <LiveLine live={file.live} />
      {file.confirmed === 'file_and_symbol' && <p>{tr('projectState.fileAndSymbolConfirmed')}</p>}
      {file.confirmed === 'file_only' && <p>{tr('projectState.fileConfirmed')}</p>}
      {file.tasks.length > 0 && (
        <ul className="space-y-0.5">
          {file.tasks.map((task, index) => (
            <li key={`${task.workflow_id}:${task.version}:${task.task}:${index}`} dir="auto">
              <Link to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task"
                params={{ projectId, workflowId: task.workflow_id, version: String(task.version), task: String(task.task) }}
                className={link}>
                {taskLabel(task.task)} v{task.version} · {word(task.action)} · {task.purpose}
                {task.commit != null ? ` · ${task.commit.slice(0, 8)}` : ''}
              </Link>
            </li>
          ))}
        </ul>
      )}
      {file.symbols.length > 0 && (
        <ul className="space-y-2">
          {file.symbols.map(symbol => <SymbolCard key={`${symbol.symbol_id}:${symbol.task}:${symbol.version}`} symbol={symbol} />)}
        </ul>
      )}
    </article>
  )
}

/** The one function or type the question names, whole. */
function OneCard({ projectId, one }: { projectId: string; one: OneSymbol }) {
  return (
    <section aria-label={tr('projectState.everythingAboutIt')} data-where-one={one.name} className="space-y-2 rounded-xl border border-border p-3 text-xs">
      <h2 dir="auto" className="font-mono text-sm font-medium">{one.name} <span className="font-normal text-muted-foreground">{one.path}:{one.line}</span></h2>
      {one.written_for === 'other_code' && <p className="text-muted-foreground">{tr('projectState.writtenForOtherCode')}</p>}
      {one.does.map((line, index) => <p key={index} dir="auto" className="text-sm">{line}</p>)}
      <Uses symbol={one} />
      {one.history.length > 0 && <div>
        <p className="text-muted-foreground">{tr('projectState.tasksThatDescribedIt')}</p>
        <ul className="space-y-0.5">{one.history.map(({ workflow_id: workflowId, version, task, behavior }) => (
          <li key={`${workflowId}:${version}:${task}`} dir="auto">
            <Link to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task"
              params={{ projectId, workflowId, version: String(version), task: String(task) }} className={link}>
              {taskLabel(task)} v{version} · {behavior.join(' ')}
            </Link>
          </li>
        ))}</ul>
      </div>}
      <pre dir="ltr" className="max-h-96 overflow-auto rounded-lg bg-muted p-2 font-mono">{one.code}</pre>
      {one.code_cut && <p>{tr('projectState.codeGoesOn')}</p>}
    </section>
  )
}

function CodeCard({ file }: { file: CodeFile }) {
  return (
    <li data-where-code={file.path} className="space-y-1 rounded-xl border border-border p-3">
      <div className="flex flex-wrap items-center gap-2">
        <span dir="auto" className="font-mono text-sm">{file.path}</span>
        {file.owner != null && <span dir="auto" className="text-muted-foreground">{ownerText(file.owner)}</span>}
      </div>
      {(file.recorded?.purpose ?? file.doc) != null && <p dir="auto">{file.recorded?.purpose ?? file.doc}</p>}
      {file.symbols.length > 0 && (
        <ul className="space-y-1">
          {file.symbols.map(symbol => (
            <li key={`${symbol.name}:${symbol.line}`}>
              <p dir="auto" className="font-mono">{symbol.name}:{symbol.line} <span className="text-muted-foreground">{word(symbol.kind)}</span></p>
              {symbol.doc != null && <p dir="auto" className="text-muted-foreground">{symbol.doc}</p>}
            </li>
          ))}
        </ul>
      )}
      {file.symbols_more > 0 && <p>{tr('projectState.moreInThisFile', { symbols_more: file.symbols_more })}</p>}
    </li>
  )
}

export function WhereView({ projectId, topic }: { projectId: string; topic?: string }) {
  const navigate = useNavigate()
  const [typed, setTyped] = useState(topic ?? '')
  const answer = useQuery({ ...codeWhereQuery(projectId, topic ?? ''), enabled: topic !== undefined })
  const data = answer.data
  return (
    <div className="space-y-4 text-sm">
      <form aria-label={tr('projectState.whereIsIt')} className="flex flex-wrap items-center gap-2"
        onSubmit={event => {
          event.preventDefault()
          void navigate({ to: '/projects/$projectId/state', params: { projectId }, search: { view: 'where', topic: typed } })
        }}>
        <input aria-label={tr('projectState.topic')} dir="auto" value={typed} onChange={event => setTyped(event.target.value)}
          className="min-w-64 flex-1 rounded-lg border border-border bg-input-background px-3 py-1.5" />
        <Button type="submit" size="sm">{tr('projectState.ask')}</Button>
        {(answer.isSuccess || answer.isError) && (
          <Button type="button" variant="outline" size="sm" onClick={() => void answer.refetch()}>{tr('projectState.askAgain')}</Button>
        )}
      </form>
      {answer.isLoading && <SkeletonContent label={tr('projectState.lookingInTheCodeAndTheRecord')} layout="rows" />}
      {answer.isError && <ErrorLine error={answer.error} />}
      {data !== undefined && (
        <div className="space-y-3">
          {data.index_note != null && <p role="status">{data.index_note}</p>}
          {data.code.length === 0 && data.entries.length === 0 && <p>{tr('projectState.nothingInTheProjectMatchesTryAnother')}</p>}
          {data.one != null && <OneCard projectId={projectId} one={data.one} />}
          {data.code.length > 0 && (
            <section aria-label={tr('projectState.inTheCode')} className="space-y-2 text-xs">
              <h2 className="text-sm font-medium">{tr('projectState.inTheCode')}</h2>
              <ul className="space-y-2">{data.code.map(file => <CodeCard key={file.path} file={file} />)}</ul>
              {data.code_more && <p>{tr('projectState.moreMatchedAddAWordToNarrow')}</p>}
            </section>
          )}
          {data.entries.length > 0 && <h2 className="font-medium">{tr('projectState.inTheRecord')}</h2>}
          {data.budget != null && <p role="status" dir="auto">{data.budget}</p>}
          {data.entries.map((entry, index) => entry.kind === 'file' ? (
            <FileCard key={`file:${entry.path}`} projectId={projectId} file={entry} />
          ) : (
            <article key={`element:${entry.element.id}:${index}`} className="space-y-2 rounded-xl border border-border p-3 text-xs">
              <div className="flex flex-wrap items-center gap-2">
                <StateBadge state={entry.state.state} />
                <Link to="/projects/$projectId/state" params={{ projectId }}
                  search={{ view: entry.element.content.kind === 'table' ? 'tables' : 'screens', element: entry.element.id }}
                  dir="auto" className={link}>
                  {entry.element.id} · {word(entry.element.content.kind)} · {entry.element.content.name}
                </Link>
              </div>
              <ElementContent element={entry.element} />
            </article>
          ))}
          {data.entries_more > 0 && <p>{tr('projectState.moreEntries', { entries_more: data.entries_more })}</p>}
        </div>
      )}
    </div>
  )
}
