// One job: ask Core where a topic is, and show its answer as Core ordered it.
import { taskLabel } from '@/api/task-label'
import { useQuery } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { useState } from 'react'
import {
  codeWhereQuery,
  type CodeFile,
  type FileEntry,
  type Live,
  type Owner,
  type Rank,
  type SymbolEntry,
  type UseLine,
} from '@/api/code-record'
import { ElementContent } from '@/app/element-content'
import { ErrorLine } from '@/app/error-line'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { projectStateMessages } from './messages'
import { StateBadge } from './state-badge'

const link = 'text-accent-line hover:underline'
const RANKS = { exact: 'rankExact', path: 'rankPath', part: 'rankPart', words: 'rankWords' } as const satisfies Record<Rank, string>

const ownerText = (owner: Owner) => `${owner.part_title}${owner.layer != null ? ` · ${owner.layer}` : ''}`

function LiveLine({ live }: { live: Live }) {
  const t = useMessages(projectStateMessages)
  if (live.state === 'confirmed') return <p>{t('liveConfirmed')}</p>
  if (live.state === 'gap') return <p dir="auto">{t('liveGap', { why: live.why })}</p>
  if (live.state === 'unchecked') return <p dir="auto">{t('liveUnchecked', { why: live.why })}</p>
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

function Uses({ symbol }: { symbol: SymbolEntry }) {
  const t = useMessages(projectStateMessages)
  const { uses_live: live, uses, uses_total: total, uses_more: more } = symbol
  if (live.state === 'not_asked') return null
  if (live.state === 'failed' || live.state === 'skipped') {
    return <p dir="auto">{t('usesNotChecked', { why: live.why })}</p>
  }
  if (live.state === 'answered' && uses.length === 0) return <p>{t('noUses')}</p>
  return (
    <div className="space-y-1">
      {live.state === 'answered' && <p>{t('usesTotal', { n: total ?? 0 })}</p>}
      {groupUses(uses).map((group, index) => (
        <div key={index}>
          <p dir="auto" className="text-muted-foreground">
            {group.owner === null ? t('noPart') : ownerText(group.owner)}
          </p>
          <ul>
            {group.lines.map((use, at) => (
              <li key={at} dir="ltr" className="font-mono">{use.path}:{use.line}</li>
            ))}
          </ul>
        </div>
      ))}
      {more > 0 && <p>{t(live.state === 'truncated' ? 'atLeastMore' : 'moreN', { n: more })}</p>}
      {live.state === 'truncated' && <p dir="auto">{live.why}</p>}
    </div>
  )
}

function SymbolCard({ symbol }: { symbol: SymbolEntry }) {
  const t = useMessages(projectStateMessages)
  return (
    <li data-where-symbol={symbol.symbol_id} className="space-y-1 rounded-lg border border-border p-2">
      <p dir="auto" className="font-medium">{t('symbolHead', { name: symbol.name, kind: symbol.kind })}</p>
      <p>{t('atDone', { value: symbol.at_done })}</p>
      <LiveLine live={symbol.live} />
      {symbol.line != null && <p>{t('lineN', { n: symbol.line })}</p>}
      {symbol.inputs.length > 0 && (
        <ul aria-label={t('inputsLabel')}>
          {symbol.inputs.map((input, index) => (
            <li key={index} dir="auto">{input.name ?? ''}: {input.type_name} · {input.meaning}</li>
          ))}
        </ul>
      )}
      {symbol.returns != null && <p dir="auto">{t('returnsLine', { type: symbol.returns.type_name, meaning: symbol.returns.meaning })}</p>}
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
  const t = useMessages(projectStateMessages)
  return (
    <article data-where-file={file.path} className="space-y-2 rounded-xl border border-border p-3 text-xs">
      <div className="flex flex-wrap items-center gap-2">
        <span dir="ltr" className="font-mono text-sm">{file.path}</span>
        <span className="text-muted-foreground">{t(RANKS[file.rank])}</span>
      </div>
      {file.owner != null && <p dir="auto">{ownerText(file.owner)}</p>}
      <LiveLine live={file.live} />
      {file.confirmed === 'file_and_symbol' && <p>{t('fileAndSymbolConfirmed')}</p>}
      {file.confirmed === 'file_only' && <p>{t('fileConfirmed')}</p>}
      {file.tasks.length > 0 && (
        <ul className="space-y-0.5">
          {file.tasks.map((task, index) => (
            <li key={`${task.workflow_id}:${task.version}:${task.task}:${index}`} dir="auto">
              <Link to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task"
                params={{ projectId, workflowId: task.workflow_id, version: String(task.version), task: String(task.task) }}
                className={link}>
                {t('fileTask', { task: taskLabel(task.task), version: task.version, action: task.action, purpose: task.purpose })}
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

function CodeCard({ file }: { file: CodeFile }) {
  const t = useMessages(projectStateMessages)
  return (
    <li data-where-code={file.path} className="space-y-1 rounded-xl border border-border p-3">
      <div className="flex flex-wrap items-center gap-2">
        <span dir="ltr" className="font-mono text-sm">{file.path}</span>
        {file.owner != null && <span dir="auto" className="text-muted-foreground">{ownerText(file.owner)}</span>}
      </div>
      {(file.recorded?.purpose ?? file.doc) != null && <p dir="auto">{file.recorded?.purpose ?? file.doc}</p>}
      {file.symbols.length > 0 && (
        <ul className="space-y-1">
          {file.symbols.map(symbol => (
            <li key={`${symbol.name}:${symbol.line}`}>
              <p dir="ltr" className="font-mono">{symbol.name}:{symbol.line} <span className="text-muted-foreground">{symbol.kind}</span></p>
              {symbol.doc != null && <p dir="auto" className="text-muted-foreground">{symbol.doc}</p>}
            </li>
          ))}
        </ul>
      )}
      {file.symbols_more > 0 && <p>{t('symbolsMore', { n: file.symbols_more })}</p>}
    </li>
  )
}

export function WhereView({ projectId, topic }: { projectId: string; topic?: string }) {
  const t = useMessages(projectStateMessages)
  const navigate = useNavigate()
  const [typed, setTyped] = useState(topic ?? '')
  const answer = useQuery({ ...codeWhereQuery(projectId, topic ?? ''), enabled: topic !== undefined })
  const data = answer.data
  return (
    <div className="space-y-4 text-sm">
      <form aria-label={t('whereForm')} className="flex flex-wrap items-center gap-2"
        onSubmit={event => {
          event.preventDefault()
          void navigate({ to: '/projects/$projectId/state', params: { projectId }, search: { view: 'where', topic: typed } })
        }}>
        <input aria-label={t('topicLabel')} dir="auto" value={typed} onChange={event => setTyped(event.target.value)}
          className="min-w-64 flex-1 rounded-lg border border-border bg-input-background px-3 py-1.5" />
        <Button type="submit" size="sm">{t('ask')}</Button>
        {(answer.isSuccess || answer.isError) && (
          <Button type="button" variant="outline" size="sm" onClick={() => void answer.refetch()}>{t('askAgain')}</Button>
        )}
      </form>
      {answer.isLoading && <SkeletonContent label={t('whereAsking')} layout="rows" />}
      {answer.isError && <ErrorLine error={answer.error} />}
      {data !== undefined && (
        <div className="space-y-3">
          {data.index_note != null && <p role="status">{data.index_note}</p>}
          {data.code.length === 0 && data.entries.length === 0 && <p>{t('whereNothing')}</p>}
          {data.code.length > 0 && (
            <section aria-label={t('inTheCode')} className="space-y-2 text-xs">
              <h2 className="text-sm font-medium">{t('inTheCode')}</h2>
              <ul className="space-y-2">{data.code.map(file => <CodeCard key={file.path} file={file} />)}</ul>
              {data.code_more && <p>{t('whereMore')}</p>}
            </section>
          )}
          {data.entries.length > 0 && <h2 className="font-medium">{t('inTheRecord')}</h2>}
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
                  {entry.element.id} · {entry.element.content.kind === 'table' ? t('kindTable') : t('kindScreen')} · {entry.element.content.name}
                </Link>
              </div>
              <ElementContent element={entry.element} />
            </article>
          ))}
          {data.entries_more > 0 && <p>{t('entriesMore', { n: data.entries_more })}</p>}
          <p className="text-xs text-muted-foreground">{t('questionsAsked', { n: data.asked })}</p>
        </div>
      )}
    </div>
  )
}
