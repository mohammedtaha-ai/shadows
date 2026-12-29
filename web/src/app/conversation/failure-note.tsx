// One job: saying why the latest turn failed, in the words Core kept of it.
import { said, tr } from '@/i18n'

export function FailureNote({ reason }: { reason: string }) {
  return (
    <div role="alert" dir="auto" className="max-h-32 overflow-y-auto rounded-lg border border-destructive-border bg-destructive/15 px-3 py-2 text-xs break-words whitespace-pre-wrap text-destructive-foreground">
      {tr('conversation.theLastTurnFailed', { reason: said(reason) })}
    </div>
  )
}
