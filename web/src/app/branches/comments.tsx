// One job: what people wrote on the pull request. Shadows follows none of it until the person sends it.
import { tr, said } from '@/i18n'
import { MessageSquare, Send } from 'lucide-react'
import type { Branch } from '@/api/branches'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'
import { useAct } from './use-act'

export function Comments({ workflowId, branch }: { workflowId: string; branch: Branch }) {
  const act = useAct(workflowId, branch.task)
  const comments = branch.pull_request?.comments ?? []
  if (comments.length === 0) return null
  // Nothing is sent to an ended branch.
  const ended = branch.state === 'merged' || branch.state === 'closed'
  const fresh = ended ? 0 : comments.filter(comment => !comment.sent).length
  const send = branch.can.send_comments
  return (
    <details className="text-xs">
      <summary className="flex w-fit cursor-pointer list-none items-center gap-2 rounded text-muted-foreground outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50">
        <MessageSquare aria-hidden className="size-3.5" />
        {tr('branches.comments', { count: comments.length })}
        {fresh > 0 && <span className="font-medium text-accent-line">{tr('branches.notSent', { fresh })}</span>}
      </summary>
      <ul className="mt-2 max-h-64 space-y-2 overflow-y-auto">
        {comments.map(comment => <li key={comment.id} className="space-y-1 rounded-lg border border-border/70 bg-muted/30 p-2">
          <p className="flex flex-wrap items-center gap-x-2 text-muted-foreground">
            <bdi className="font-medium text-foreground">{comment.author}</bdi>
            {comment.path !== null && <bdi dir="ltr" className="min-w-0 truncate font-mono text-2xs">{comment.path}{comment.line !== null && `:${comment.line}`}</bdi>}
            {comment.sent && <span>{tr('branches.sentToAnExecutor')}</span>}
            {comment.url !== null && <a href={comment.url} target="_blank" rel="noreferrer" className="ms-auto underline underline-offset-2">{tr('branches.onGithub')}</a>}
          </p>
          <p dir="auto" className="whitespace-pre-wrap break-words">{comment.body}</p>
        </li>)}
      </ul>
      {fresh > 0 && <div className="mt-2 space-y-1">
        <Button size="sm" variant="outline" disabled={!send.allowed || act.isPending} onClick={() => act.mutate('send_comments')}>
          <Send />{tr('branches.sendToAnExecutor')}
        </Button>
        {!send.allowed && <p dir="auto" className="text-muted-foreground">{said(send.reason ?? '')}</p>}
        {send.allowed && <p className="text-muted-foreground">{tr('branches.anyoneCanWriteTheseReadThemBefore')}</p>}
        {act.error !== null && <ErrorLine error={act.error} />}
      </div>}
    </details>
  )
}
