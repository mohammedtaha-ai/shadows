// One job: words said aloud on a call, told apart from what was typed and from the agent's replies.
import { AudioLines, Mic } from 'lucide-react'
import type { ThreadEntry } from '@/api/threads'
import { tr } from '@/i18n'

export function SpokenWords({ entry }: { entry: ThreadEntry }) {
  if (entry.author.kind === 'User') return (
    <div className="flex justify-end">
      <div className="flex max-w-[82%] items-start gap-2 rounded-2xl rounded-ee-md border border-dashed border-accent-line/45 px-4 py-2.5 text-sm">
        <Mic role="img" aria-label={tr('conversation.youSaidAloud')} className="mt-1 size-3.5 shrink-0 text-accent-line" />
        <p dir="auto" className="min-w-0 text-start whitespace-pre-wrap text-foreground [unicode-bidi:plaintext]">{entry.body}</p>
      </div>
    </div>
  )
  return (
    <div className="flex max-w-[82%] items-start gap-2 text-sm">
      <AudioLines role="img" aria-label={tr('conversation.theVoiceSaid')} className="mt-1 size-3.5 shrink-0 text-accent-line" />
      <p dir="auto" className="min-w-0 text-start whitespace-pre-wrap text-muted-foreground [unicode-bidi:plaintext]">{entry.body}</p>
    </div>
  )
}
