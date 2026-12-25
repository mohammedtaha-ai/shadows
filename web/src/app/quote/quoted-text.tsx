// One job: a person's words as their bubble shows them, quotes drawn as quotes.
import { quoteParts } from './wire'

export function QuotedText({ text }: { text: string }) {
  const parts = quoteParts(text)
  if (!parts.some(part => part.quoted)) return <p dir="auto" className="whitespace-pre-wrap">{text}</p>
  return (
    <div className="space-y-1.5">
      {parts.map((part, index) => part.quoted
        ? <blockquote key={index} dir="auto"
            className="border-s-2 border-accent-line/70 ps-2.5 text-start text-[0.8125rem] whitespace-pre-wrap text-muted-foreground [unicode-bidi:plaintext]">{part.text}</blockquote>
        : <p key={index} dir="auto" className="text-start whitespace-pre-wrap [unicode-bidi:plaintext]">{part.text}</p>)}
    </div>
  )
}
