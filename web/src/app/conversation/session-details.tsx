// One job: the open conversation at a glance in the side panel: what it runs on, how full it is,
// what it changed and what still runs behind it.
import { Bot, ChevronRight, FileDiff, Folder } from 'lucide-react'
import { useEffect, useState, type ReactNode } from 'react'
import type { BackgroundTask, Limits, SubagentCard } from '@/stream'
import { activityMessages } from './activity-messages'
import { statusText } from './status-text'
import { BackgroundTasks } from './background-tasks'
import { ContextFiguresView } from './context-ring'
import type { FileEdits } from './session-edits'
import type { ContextFigures } from './usage'
import { useMessages } from '@/i18n'
import { conversationMessages } from './conversation-messages'

export interface SessionFacts { readonly label: string; readonly value: string }

export function SessionDetails({ threadId, facts, directory, context, limits, edits, tasks, subagents, onOpenChanges, onOpenSubagent }: {
  threadId: string
  facts: readonly SessionFacts[]
  directory: string | null | undefined
  context: ContextFigures | null
  limits: Limits | null
  edits: readonly FileEdits[]
  tasks: readonly BackgroundTask[]
  subagents: readonly SubagentCard[]
  onOpenChanges: () => void
  onOpenSubagent: (id: string) => void
}) {
  const t = useMessages(conversationMessages)
  const say = useMessages(activityMessages)
  const [now, setNow] = useState(() => Math.floor(Date.now() / 1000))
  useEffect(() => {
    const timer = setInterval(() => setNow(Math.floor(Date.now() / 1000)), 60_000)
    return () => clearInterval(timer)
  }, [])
  const sum = (key: 'added' | 'removed') => edits.reduce((total, file) => total + file[key], 0)
  return (
    <div className="min-h-0 flex-1 divide-y divide-border/70 overflow-y-auto">
      <Card title={t('session')}>
        <dl className="grid grid-cols-[6.5rem_minmax(0,1fr)] gap-y-1.5 text-[0.8125rem]">
          {facts.map(fact => <div key={fact.label} className="contents">
            <dt className="text-muted-foreground">{fact.label}</dt><dd className="truncate"><bdi>{fact.value}</bdi></dd>
          </div>)}
        </dl>
        {directory != null && <p className="flex items-center gap-1.5 text-xs text-muted-foreground" title={directory}>
          <Folder aria-hidden className="size-3.5 shrink-0" /><bdi dir="ltr" className="truncate font-mono">{directory}</bdi>
        </p>}
      </Card>
      <section aria-label={t('contextAndLimits')} className="p-4"><ContextFiguresView usage={context} limits={limits} now={now} /></section>
      <Card title={t('changes')}>
        {edits.length === 0 ? <Empty>{t('noEdits')}</Empty> : (
          <button type="button" onClick={onOpenChanges} className="-mx-2 flex w-[calc(100%+1rem)] items-center gap-2 rounded-lg px-2 py-1.5 text-start text-[0.8125rem] hover:bg-muted">
            <FileDiff aria-hidden className="size-4 text-muted-foreground" />
            <span className="flex-1">{edits.length === 1 ? t('oneFile') : t('manyFiles', { n: edits.length })}</span>
            <span className="font-mono text-xs text-success">+{sum('added')}</span>
            <span className="font-mono text-xs text-destructive-foreground">−{sum('removed')}</span>
            <ChevronRight aria-hidden className="size-3.5 text-faint-foreground rtl:-scale-x-100" />
          </button>
        )}
      </Card>
      <Card title={t('backgroundTasks')}>
        {tasks.length === 0 ? <Empty>{t('nothingBackground')}</Empty> : <BackgroundTasks threadId={threadId} tasks={tasks} />}
      </Card>
      {subagents.length > 0 && <Card title={t('subagents')}>
        <ul className="-mx-2">
          {subagents.map(card => <li key={card.id}>
            <button type="button" onClick={() => onOpenSubagent(card.id)} className="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-start text-[0.8125rem] hover:bg-muted">
              <Bot aria-hidden className="size-4 shrink-0 text-muted-foreground" />
              <span dir="auto" className="min-w-0 flex-1 truncate text-start">{card.title || say('subagent')}</span>
              <span className="text-xs text-muted-foreground">{statusText(card.status, t)}</span>
            </button>
          </li>)}
        </ul>
      </Card>}
    </div>
  )
}

function Card({ title, children }: { title: string; children: ReactNode }) {
  return <section aria-label={title} className="space-y-2.5 p-4">
    <h3 className="text-xs font-semibold tracking-wide">{title}</h3>
    {children}
  </section>
}
const Empty = ({ children }: { children: ReactNode }) => <p className="text-[0.8125rem] text-muted-foreground">{children}</p>
