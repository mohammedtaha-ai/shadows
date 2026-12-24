import type { Attempt } from '@/api/runs'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { conversationMessages } from './conversation-messages'
import { Messages } from './messages'
import { useConversation } from './use-conversation'
import { useSettingNames } from '@/app/setting-names'

type ExecutorThread = Pick<Attempt, 'id' | 'thread_id' | 'harness' | 'model' | 'effort'>

/** The read-only executor thread shared by the task page and the conversation dock. */
export function RunTab({ attempt, projectId }: { attempt: ExecutorThread | null; projectId: string }) {
  const t = useMessages(conversationMessages)
  const names = useSettingNames()
  if (attempt === null) return <p className="px-6 py-4 text-sm text-faint-foreground">{t('noAttempt')}</p>
  return <>
    <dl className="flex flex-wrap gap-x-6 gap-y-2 border-b border-border px-6 py-3 text-xs">
      <div><dt className="text-muted-foreground">{t('cli')}</dt><dd>{attempt.harness}</dd></div>
      <div><dt className="text-muted-foreground">{t('model')}</dt><dd>{attempt.model}</dd></div>
      <div><dt className="text-muted-foreground">{t('effort')}</dt><dd>{attempt.effort == null ? t('noneRecorded') : names.name('effort', attempt.effort)}</dd></div>
    </dl>
    <RunThread key={attempt.thread_id} attempt={attempt} projectId={projectId} />
  </>
}

function RunThread({ attempt, projectId }: { attempt: ExecutorThread; projectId: string }) {
  const t = useMessages(conversationMessages)
  const run = useConversation(attempt.thread_id, undefined, projectId)
  return <>
    {run.entries.error !== null && <div className="px-6 py-4"><ErrorLine error={run.entries.error} /></div>}
    <Messages entries={run.entries.data} history={run.entries} loading={!run.stream.caughtUp && !run.entries.isError}
      reply={run.reply} running={run.running !== null} thinking={run.thinking} label={run.label}
      operations={run.operations} models={[]} harness={attempt.harness} forkFrom={null} projectId={projectId} toolSource={{ kind: 'attempt', id: attempt.id }}
      readOnly emptyText={t('noExecutorMessages')} onPointAt={() => {}} subagents={[]} tools={run.stream.tools}
      todos={run.stream.todos} onOpenSubagent={() => {}} onOpenContext={() => {}} />
  </>
}
