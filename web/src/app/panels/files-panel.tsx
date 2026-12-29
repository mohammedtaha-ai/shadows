// One job: the project's files as a tree, with the way from a file to what the project knows about it.
import { tr } from '@/i18n'
import { useInfiniteQuery, useMutation, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useVirtualizer } from '@tanstack/react-virtual'
import { cn } from 'cn'
import { ChevronRight, File, FileCode2, FileSearch, Folder, FolderOpen, RefreshCw, Search } from 'lucide-react'
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from 'react'
import { codeFilesQuery, refreshCodeFiles } from '@/api/code'
import { CopyButton } from '@/app/copy-button'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { fileRows } from './file-tree'
import type { PanelProps } from './panel'
import { SourceView } from './source-view'

// Read ahead this far by itself; a larger project continues on demand.
const READ_AHEAD = 10
const ROW = 28
const EXCLUDED: Record<string, string> = { dependencies: tr('panels.dependencies'), ignored: tr('panels.ignored'), secret: tr('panels.secret'), link: tr('panels.link') }

/** `chosen` and `line`: a file another page asked for, and the line it spoke of. */
export interface FilesState { open: string[]; chosen?: string; line?: number }

export function FilesPanel({ context: { projectId }, state, onState }: PanelProps<FilesState>) {
  const cache = useQueryClient()
  const files = useInfiniteQuery(codeFilesQuery(projectId))
  const refresh = useMutation({ mutationFn: () => refreshCodeFiles(cache, projectId) })
  const [filter, setFilter] = useState('')
  const [picked, setPicked] = useState<{ path: string; over?: string } | null>(null)
  // A newer request from outside wins over the row picked before it.
  const asked = state?.chosen
  const chosen = picked !== null && picked.over === asked ? picked.path : asked ?? null
  const setChosen = (path: string) => setPicked({ path, over: asked })
  const pages = files.data?.pages
  const { hasNextPage, isFetchingNextPage, fetchNextPage } = files
  const readOn = hasNextPage && !isFetchingNextPage && !files.isError && (pages?.length ?? 0) < READ_AHEAD
  useEffect(() => { if (readOn) void fetchNextPage() }, [readOn, fetchNextPage])
  const open = useMemo(() => new Set(state?.open ?? []), [state])
  const entries = useMemo(() => pages?.flatMap(page => page.entries) ?? [], [pages])
  const rows = useMemo(() => fileRows(entries, open, filter), [entries, open, filter])
  const scroller = useRef<HTMLDivElement>(null)
  // oxlint-disable-next-line react/incompatible-library -- The virtualizer is read only here, never passed down.
  const list = useVirtualizer({ count: rows.length, getScrollElement: () => scroller.current, estimateSize: () => ROW, overscan: 12 })
  const listing = pages?.at(-1)?.state
  const askedAt = asked === undefined ? -1 : rows.findIndex(row => row.entry.path === asked)
  useEffect(() => { if (askedAt >= 0) list.scrollToIndex(askedAt, { align: 'center' }) }, [askedAt, list])

  const toggle = (path: string) => {
    const next = new Set(open)
    if (!next.delete(path)) next.add(path)
    onState({ ...state, open: [...next] })
  }
  const at = rows.findIndex(row => row.entry.path === chosen)
  const move = (index: number) => {
    const row = rows[Math.max(0, Math.min(rows.length - 1, index))]
    if (row === undefined) return
    setChosen(row.entry.path)
    list.scrollToIndex(rows.indexOf(row))
  }
  const keyDown = (event: KeyboardEvent) => {
    const row = rows[at]
    const isOpen = row?.folder === true && open.has(row.entry.path)
    if (event.key === 'ArrowDown') move(at + 1)
    else if (event.key === 'ArrowUp') move(at - 1)
    else if (event.key === 'Home') move(0)
    else if (event.key === 'End') move(rows.length - 1)
    else if (row?.folder && (event.key === 'Enter' || event.key === ' ' || (event.key === 'ArrowRight' && !isOpen) || (event.key === 'ArrowLeft' && isOpen))) toggle(row.entry.path)
    else return
    event.preventDefault()
  }
  const selected = rows[at]

  return (
    <section aria-label={tr('panels.projectFiles')} className="flex min-h-0 flex-1 flex-col">
      <div className="flex items-center gap-1.5 p-2.5">
        <div className="relative flex-1">
          <Search aria-hidden className="pointer-events-none absolute start-2.5 top-1/2 size-3.5 -translate-y-1/2 text-faint-foreground" />
          <input type="search" aria-label={tr('panels.filterFiles')} placeholder={tr('panels.filterFiles')} value={filter} onChange={event => setFilter(event.target.value)}
            className="h-8 w-full rounded-lg border border-border bg-input-background ps-8 pe-2 text-xs outline-none placeholder:text-faint-foreground focus:border-accent-line/60" />
        </div>
        <Button variant="ghost" size="icon-sm" aria-label={tr('panels.readTheFolderAgain')} title={tr('panels.readTheFolderAgain')} disabled={refresh.isPending} onClick={() => refresh.mutate()}>
          <RefreshCw aria-hidden className={cn(refresh.isPending && 'motion-safe:animate-spin')} />
        </Button>
      </div>
      {(files.error ?? refresh.error) !== null && <div className="px-3 pb-2"><ErrorLine error={(files.error ?? refresh.error)!} onRetry={() => void files.refetch()} /></div>}
      {files.isPending && <SkeletonContent label={tr('panels.readingTheFiles')} className="px-3" />}
      {pages !== undefined && rows.length === 0 && <p className="px-4 py-2 text-sm text-muted-foreground">
        {filter.trim() !== '' ? tr('panels.noFileMatches') : listing === 'indexing' ? tr('panels.readingTheFolder') : listing === 'missing' ? tr('panels.theProjectsFolderIsNotThereAny') : tr('panels.theFolderIsEmpty')}
      </p>}
      <div ref={scroller} role="tree" aria-label={tr('panels.files')} tabIndex={0} onKeyDown={keyDown} aria-activedescendant={selected && `file-${at}`}
        className="min-h-0 flex-1 overflow-y-auto px-1.5 pb-2 outline-none focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset" dir="ltr">
        <div style={{ height: list.getTotalSize() }} className="relative">
          {list.getVirtualItems().map(({ index, start }) => {
            const { entry, name, depth, folder } = rows[index]!
            const isOpen = folder && open.has(entry.path)
            const Icon = folder ? isOpen ? FolderOpen : Folder : entry.language !== null ? FileCode2 : File
            return (
              <div key={entry.path} id={`file-${index}`} role="treeitem" aria-level={depth + 1} aria-expanded={folder ? isOpen : undefined}
                aria-selected={entry.path === chosen} title={entry.path}
                onClick={() => { setChosen(entry.path); if (folder) toggle(entry.path) }}
                style={{ top: start, height: ROW, paddingInlineStart: 6 + depth * 14 }}
                className={cn('absolute inset-x-0 flex cursor-default items-center gap-1.5 rounded-md pe-2 text-[13px]',
                  entry.path === chosen ? 'bg-accent text-accent-foreground' : 'hover:bg-muted', entry.kind === 'excluded' && 'text-faint-foreground')}>
                <ChevronRight aria-hidden className={cn('size-3.5 shrink-0 text-faint-foreground transition-transform', isOpen && 'rotate-90', !folder && 'invisible')} />
                <Icon aria-hidden className={cn('size-4 shrink-0', folder ? 'text-accent-line/80' : 'text-muted-foreground')} />
                <span className="truncate">{name}</span>
                {entry.excluded_reason !== null && <span className="ms-auto shrink-0 text-2xs">{EXCLUDED[entry.excluded_reason] ?? entry.excluded_reason}</span>}
              </div>
            )
          })}
        </div>
      </div>
      {hasNextPage && !readOn && <button type="button" disabled={isFetchingNextPage} onClick={() => void fetchNextPage()}
        className="border-t border-border/70 px-4 py-2 text-xs font-medium text-accent-line hover:bg-muted">
        {isFetchingNextPage ? tr('panels.readingMore') : tr('panels.readReadMore', { count: entries.length })}
      </button>}
      {selected !== undefined && !selected.folder && <>
        <footer className="flex items-center gap-1 border-t border-border/70 px-3 py-1.5">
          <bdi dir="ltr" className="min-w-0 flex-1 truncate font-mono text-xs text-muted-foreground">{selected.entry.path}{selected.entry.path === asked && state?.line !== undefined && `:${state.line}`}</bdi>
          <CopyButton text={selected.entry.path} size="icon-xs" />
          <Link to="/projects/$projectId/state" params={{ projectId }} search={{ view: 'where', topic: selected.entry.path }}
            className="flex shrink-0 items-center gap-1 rounded-md px-1.5 py-1 text-xs text-accent-line hover:bg-muted">
            <FileSearch aria-hidden className="size-3.5" /> {tr('panels.whatIsItFor')}
          </Link>
        </footer>
        {selected.entry.kind !== 'excluded' && <div role="region" aria-label={tr('panels.fileText')} tabIndex={0} className="max-h-[55%] shrink-0 overflow-auto border-t border-border/70 bg-background/40">
          <SourceView key={`${selected.entry.path}:${selected.entry.path === asked ? state?.line : ''}`} projectId={projectId} path={selected.entry.path}
            line={selected.entry.path === asked ? state?.line : undefined} />
        </div>}
      </>}
    </section>
  )
}
