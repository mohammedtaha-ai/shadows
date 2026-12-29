// One job: the quotes that go with the next message, above the message box.
import { tr } from '@/i18n'
import { Reply, X } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { useQuotes } from './context'

export function QuoteChips({ disabled = false }: { disabled?: boolean }) {
  const { quotes, edit, remove } = useQuotes()
  if (quotes.length === 0) return null
  return (
    <ul aria-label={tr('quote.quotedWords')} className="max-h-40 space-y-1.5 overflow-y-auto">
      {quotes.map(quote => (
        <li key={quote.id} className="flex items-center gap-1 rounded-xl border border-border bg-card pe-1 shadow-2xs">
          <button type="button" disabled={disabled} title={quote.text}
            onClick={event => edit(quote, event.currentTarget.getBoundingClientRect())}
            className="flex min-w-0 flex-1 items-center gap-2 rounded-xl px-2.5 py-2 text-start text-xs outline-none enabled:hover:bg-accent/15 focus-visible:ring-3 focus-visible:ring-ring/50">
            <Reply aria-hidden className="size-3.5 shrink-0 text-accent-line" />
            <span dir="auto" className="min-w-0 flex-1 truncate text-start text-muted-foreground">{quote.text.replace(/\s+/g, ' ')}</span>
            {quote.reply !== '' && <span className="shrink-0 rounded-md bg-accent/25 px-1.5 py-0.5 text-[0.6875rem] font-medium text-foreground">{tr('quote.withReply')}</span>}
          </button>
          <Button type="button" size="icon-sm" variant="ghost" disabled={disabled} aria-label={tr('quote.removeQuote')}
            className="text-muted-foreground" onClick={() => remove([quote.id])}>
            <X aria-hidden />
          </Button>
        </li>
      ))}
    </ul>
  )
}
