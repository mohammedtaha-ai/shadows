// One job: the lines of one project file as it is now, opened at the line somebody spoke of.
import { tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { cn } from 'cn'
import { useEffect, useRef, useState } from 'react'
import { sourceQuery } from '@/api/code'
import { SkeletonContent } from '@/components/ui/skeleton'

const LINES = 200

export function SourceView({ projectId, path, line }: { projectId: string; path: string; line?: number }) {
  // The page that has the line with some of what stands before it.
  const [start, setStart] = useState(() => Math.max(1, (line ?? 1) - 40))
  const source = useQuery(sourceQuery(projectId, path, start, LINES))
  const spoken = useRef<HTMLDivElement>(null)
  const page = source.data
  useEffect(() => { spoken.current?.scrollIntoView({ block: 'center' }) }, [page])
  if (source.isPending) return <SkeletonContent label={tr('panels.readingTheFile')} className="px-3 py-2" />
  if (source.error) return <p className="px-3 py-2 text-xs text-muted-foreground">{tr('panels.thisFileCannotBeShownItIs')}</p>
  const lines = page!.text.replace(/\n$/, '').split('\n')
  const turn = 'w-full px-3 py-1 text-start text-xs font-medium text-accent-line hover:bg-muted'
  return <div dir="ltr" className="font-mono text-xs leading-5">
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
