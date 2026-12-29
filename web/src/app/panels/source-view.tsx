// One job: the lines of one project file as it is now, opened at the line somebody spoke of.
import { tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { cn } from 'cn'
import { useEffect, useRef, useState } from 'react'
import { sourceQuery } from '@/api/code'
import { SkeletonContent } from '@/components/ui/skeleton'

import { CopyButton } from '@/app/copy-button'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogTitle, DialogDescription, DialogFooter } from '@/components/ui/dialog'

const LINES = 200

export function SourceView({ projectId, path, line }: { projectId: string; path: string; line?: number }) {
  // The page that has the line with some of what stands before it.
  const [start, setStart] = useState(() => Math.max(1, (line ?? 1) - 40))
  const source = useQuery(sourceQuery(projectId, path, start, LINES))
  const spoken = useRef<HTMLDivElement>(null)
  const [draft, setDraft] = useState<{ original: string; text: string; digest: string }>()
  const [confirm, setConfirm] = useState(false)
  const page = source.data
  useEffect(() => { spoken.current?.scrollIntoView({ block: 'center' }) }, [page])
  if (source.isPending) return <SkeletonContent label={tr('panels.readingTheFile')} className="px-3 py-2" />
  if (source.error && !source.data) return <p className="px-3 py-2 text-xs text-muted-foreground">{tr('panels.thisFileCannotBeShownItIs')}</p>
  const lines = page!.text.replace(/\n$/, '').split('\n')
  const turn = 'w-full px-3 py-1 text-start text-xs font-medium text-accent-line hover:bg-muted'
  return <div dir="ltr" className="font-mono text-xs leading-5">
    {start === 1 && !page!.truncated && <Button variant="ghost" size="sm"
      onClick={() => setDraft({ original: page!.text, text: page!.text, digest: page!.digest })}>
      {tr('panels.editCopy')}
    </Button>}
    {draft && <Dialog open onOpenChange={open => {
      if (!open && draft.text !== draft.original) setConfirm(true)
      else if (!open) setDraft(undefined)
    }}>
      <DialogContent className="sm:max-w-3xl">
        <DialogTitle>{tr('panels.editCopy')} · <bdi dir="ltr">{path}</bdi></DialogTitle>
        <DialogDescription>{tr('panels.copyOnly')}</DialogDescription>
        {(page!.digest !== draft.digest || source.error) && <p role="alert">{tr('panels.staleCopy')}</p>}
        <textarea dir="ltr" spellCheck={false} aria-label={tr('panels.editCopy')}
          className="h-[50vh] w-full rounded border border-border bg-background p-3 font-mono text-sm"
          value={draft.text} onChange={event => {
            setConfirm(false)
            setDraft({ ...draft, text: event.target.value })
          }} />
        <DialogFooter>
          <CopyButton text={draft.text} size="icon-xs" />
          {confirm && <Button variant="outline" onClick={() => {
            setConfirm(false)
            setDraft(undefined)
          }}>{tr('panels.discardCopy')}</Button>}
        </DialogFooter>
      </DialogContent>
    </Dialog>}
    {start > 1 && <button type="button" className={turn} onClick={() => setStart(Math.max(1, start - LINES))}>{tr('panels.earlierLines')}</button>}
    {page!.end_line < start ? <p className="px-3 py-2 text-muted-foreground">{tr('panels.theFileIsEmptyHere')}</p> : <div className="w-max min-w-full py-1">
      {lines.map((text, index) => {
        const number = start + index
        return <div key={number} ref={number === line ? spoken : undefined} aria-current={number === line ? 'location' : undefined}
          className={cn('flex px-3', number === line && 'bg-accent-line/20')}>
          <span aria-hidden className="w-10 shrink-0 pe-3 text-end text-faint-foreground select-none">{number}</span>
          <span className="whitespace-pre">{text}</span>
        </div>
      })}
    </div>}
    {page!.truncated && <button type="button" className={turn} onClick={() => setStart(page!.end_line + 1)}>{tr('panels.laterLines')}</button>}
  </div>
}
