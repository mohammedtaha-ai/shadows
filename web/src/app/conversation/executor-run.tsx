import { tr } from '@/i18n'
import { plainModel } from '@/api/model-groups'
import type { Attempt } from '@/api/runs'
import { ErrorLine } from '../error-line'
import { LimitNote } from './limit-note'
import { Messages } from './messages'
import { useConversation } from './use-conversation'

type ExecutorThread = Pick<Attempt, 'id' | 'thread_id' | 'harness' | 'model' | 'effort'>

/** The read-only executor thread shared by the task page and the conversation dock. */
export function RunTab({ attempt, projectId }: { attempt: ExecutorThread | null; projectId: string }) {
  if (attempt === null) return <p className="px-6 py-4 text-sm text-faint-foreground">{tr('conversation.noAttemptYet')}</p>
  return <>
    <dl className="flex flex-wrap gap-x-6 gap-y-2 border-b border-border px-6 py-3 text-xs">
      <div><dt className="text-muted-foreground">{tr('conversation.cli')}</dt><dd>{attempt.harness}</dd></div>
      <div><dt className="text-muted-foreground">{tr('conversation.model')}</dt><dd>{plainModel(attempt.model)}</dd></div>
      <div><dt className="text-muted-foreground">{tr('conversation.effort')}</dt><dd>{attempt.effort ?? tr('conversation.noneRecorded')}</dd></div>
    </dl>
    <RunThread key={attempt.thread_id} attempt={attempt} projectId={projectId} />
  </>
}

function RunThread({ attempt, projectId }: { attempt: ExecutorThread; projectId: string }) {
  const run = useConversation(attempt.thread_id, undefined, projectId)
  const cut = run.running === null ? run.operations?.[0]?.limit ?? null : null
  return <>
    {cut !== null && <div className="px-6 py-3">
      <LimitNote cut={cut} model={attempt.model} account={tr('conversation.theExecutorsAccount')}><span>{tr('conversation.chooseAnotherExecutorInDetailsThenStart')}</span></LimitNote>
    </div>}
    {run.entries.error !== null && <div className="px-6 py-4"><ErrorLine error={run.entries.error} /></div>}
    <Messages entries={run.entries.data} history={run.entries} loading={!run.stream.caughtUp && !run.entries.isError}
      reply={run.reply} running={run.running !== null} thinking={run.thinking} label={run.label}
      operations={run.operations} models={[]} harness={attempt.harness} forkFrom={null} projectId={projectId} toolSource={{ kind: 'attempt', id: attempt.id }}
      readOnly emptyText={tr('conversation.noExecutorMessagesYet')} onPointAt={() => {}} subagents={[]} tools={run.stream.tools}
      todos={run.stream.todos} onOpenSubagent={() => {}} onOpenContext={() => {}} />
  </>
}
