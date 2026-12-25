
import { useQuery } from '@tanstack/react-query'
import { useCallback, useEffect, useState } from 'react'
import type { PlanningThread } from '@/api/threads'
import { operationsQuery } from '@/api/threads'
import { useMessages } from '@/i18n'
import { PanelContent, usePanels } from '@/app/panels'
import { TopBarContent } from '@/app/shell/top-bar'
import { ErrorLine } from '../error-line'
import { forgetThread } from '../kept-words'
import { conversationMessages } from './conversation-messages'
import { ContextRecordPanel } from './context-record-panel'
import { Messages } from './messages'
import { SubagentPanel } from './subagent-panel'
import { useEntryHistory } from './use-entry-history'
import { subagentOf } from './tool-text'

export function DeletedConversation({ thread, projectId }: { thread: PlanningThread; projectId: string }) {
  const t = useMessages(conversationMessages)
  // Deleted from another place while it was open here.
  useEffect(() => forgetThread(thread.id), [thread.id])
  const entries = useEntryHistory(thread.id)
  const operations = useQuery(operationsQuery(thread.id))
  const error = entries.error ?? operations.error
  const { open } = usePanels()
  const [subagentId, setSubagentId] = useState<string | null>(null)
  const [recordOf, setRecordOf] = useState<string | null>(null)
  const openSubagent = useCallback((id: string) => { setSubagentId(id); open('subagent') }, [open])
  const openContext = useCallback((id: string) => { setRecordOf(id); open('record') }, [open])
  const card = subagentId === null ? null : entries.data?.map(subagentOf).find(c => c?.id === subagentId) ?? null
  const context = recordOf === null ? null : operations.data?.find(op => op.id === recordOf)?.invocation?.planning_context
  return (
    <div className="flex h-full min-h-0 min-w-0 flex-col">
        <TopBarContent><h1 className="min-w-0 truncate px-2 text-sm font-medium"><bdi>{thread.title}</bdi></h1></TopBarContent>
        <p className="border-b border-border bg-muted/40 px-6 py-3 text-sm text-muted-foreground">
          {t('deleted')}
        </p>
        {error !== null && <div className="px-6 pt-3"><ErrorLine error={error} onRetry={() => {
          if (entries.error !== null) void entries.refetch()
          if (operations.error !== null) void operations.refetch()
        }} /></div>}
        <Messages
          entries={entries.data} history={entries} loading={entries.isPending}
          reply={null} running={false} thinking={false} label={undefined}
          operations={operations.data} models={[]} harness={thread.harness}
          forkFrom={null} projectId={projectId} jumpable={false} onPointAt={() => {}}
          subagents={[]} tools={{}} todos={{}} onOpenSubagent={openSubagent}
          onOpenContext={openContext}
        />
      <PanelContent id="subagent">{card !== null && <SubagentPanel card={card} />}</PanelContent>
      <PanelContent id="record">
        {recordOf !== null && context != null && <ContextRecordPanel operationId={recordOf} state={context} />}
      </PanelContent>
    </div>
  )
}
