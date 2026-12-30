// One job: a sent message's marks as the person reads them, one card for each page.
import { useId, useState } from 'react'
import { ChevronDown } from 'lucide-react'
import { tr } from '@/i18n'
import { Button } from '@/components/ui/button'
import { ImageZoom } from '@/app/conversation/image-zoom'
import { chosenName } from './describe'
import { MarkNumber } from './number'
import type { SentMark, SentPage } from './read'

/** `pictures` is one address for each page, or null when the pages have none. */
export function MarkedPages({ pages, pictures }: { pages: readonly SentPage[]; pictures: readonly string[] | null }) {
  return pages.map((page, index) => <PageCard key={index} page={page} picture={pictures?.[index] ?? null} />)
}

// Only as wide as its words, a line with its own direction still sits on the card's side.
const OWN = 'w-fit max-w-full'

function PageCard({ page, picture }: { page: SentPage; picture: string | null }) {
  const [open, setOpen] = useState(false)
  const list = useId()
  const address = page.url.replace(/^https?:\/\//, '')
  return (
    <div className="surface-panel max-w-full min-w-0 rounded-2xl p-3 text-start">
      <div className="flex items-center gap-3">
        {picture !== null && <div className="shrink-0">
          <ImageZoom src={picture} alt={page.title || address} loading="lazy" className="size-14 rounded-lg border border-border object-cover object-top" />
        </div>}
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2">
            <div className="min-w-0 flex-1">
              {page.title !== '' && <p dir="auto" className={`${OWN} truncate text-sm font-medium text-foreground`}>{page.title}</p>}
            </div>
            <Button size="sm" variant="ghost" className="shrink-0 text-muted-foreground" aria-expanded={open} aria-controls={list} onClick={() => setOpen(!open)}>
              {tr('pageMarks.details')}
              <ChevronDown aria-hidden data-icon="inline-end" className={open ? 'rotate-180' : undefined} />
            </Button>
          </div>
          <p dir="ltr" title={page.url} className={`${OWN} truncate ${page.title === '' ? 'text-sm font-medium text-foreground' : 'text-xs text-muted-foreground'}`}>{address}</p>
        </div>
      </div>
      <ol id={list} aria-label={tr('pageMarks.marksOnThePage')} className="mt-3 space-y-2.5">
        {page.marks.map((mark, index) => <Mark key={index} mark={mark} open={open} />)}
      </ol>
    </div>
  )
}

function Mark({ mark, open }: { mark: SentMark; open: boolean }) {
  const name = chosenName({ ...mark, component: mark.component.split(/ in | \(/)[0]!, last: mark.selector })
  return (
    <li className="flex items-start gap-2.5">
      <span className="shrink-0"><MarkNumber id={mark.id} /></span>
      <div className="min-w-0 flex-1">
        {mark.comment === ''
          ? <p className="text-sm text-muted-foreground">{tr('pageMarks.noComment')}</p>
          : <p dir="auto" className={`${OWN} text-sm wrap-anywhere text-foreground`}>{mark.comment}</p>}
        <bdi className={`${OWN} block truncate text-xs text-muted-foreground`}>{name}</bdi>
        {open && <p dir="ltr" className="mt-1 rounded-md bg-muted/60 px-2 py-1.5 font-mono text-xs wrap-anywhere text-muted-foreground select-text">{mark.facts}</p>}
      </div>
    </li>
  )
}
