// One job: the project's files as a tree to choose from, with the ones that hold unsaved text on top.
import { useInfiniteQuery, useMutation, useQueryClient } from '@tanstack/react-query'
import { useVirtualizer } from '@tanstack/react-virtual'
import { cn } from 'cn'
import { ChevronRight, File, FileCode2, FilePen, Folder, FolderOpen, RefreshCw, Search } from 'lucide-react'
import { useEffect, useMemo, useRef, type KeyboardEvent } from 'react'
import { codeFilesQuery, type InventoryEntry, refreshCodeFiles } from '@/api/code'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useLocale, useMessages } from '@/i18n'
import { CopyButton } from '../copy-button'
import { ErrorLine } from '../error-line'
import { useUnsavedFiles } from '../kept-edits'
import { fileRows } from './file-tree'
import type { FilesState } from './files-state'
import { panelsMessages } from './messages'
import { WhatForLink } from './what-for-link'

// Read ahead this far by itself; a larger project continues on demand.
const READ_AHEAD = 10
const ROW = 28
const EXCLUDED = ['dependencies', 'ignored', 'secret', 'link'] as const

export function FileList({ projectId, state, onState, filter, onFilter, focus, onOpen }: {
  projectId: string
  state: FilesState
  onState: (next: FilesState) => void
  filter: string
  onFilter: (next: string) => void
  /** The person was sent here, so the list takes the keyboard. */
  focus: boolean
  onOpen: (path: string) => void
}) {
  const t = useMessages(panelsMessages)
  const { direction } = useLocale()
  const cache = useQueryClient()
  const files = useInfiniteQuery(codeFilesQuery(projectId))
  const refresh = useMutation({ mutationFn: () => refreshCodeFiles(cache, projectId) })
  const unsaved = useUnsavedFiles(projectId)
  const pages = files.data?.pages
  const { hasNextPage, isFetchingNextPage, fetchNextPage } = files
  const readOn = hasNextPage && !isFetchingNextPage && !files.isError && (pages?.length ?? 0) < READ_AHEAD
  useEffect(() => { if (readOn) void fetchNextPage() }, [readOn, fetchNextPage])
  const open = useMemo(() => new Set(state.open), [state.open])
  const entries = useMemo(() => pages?.flatMap(page => page.entries) ?? [], [pages])
  const rows = useMemo(() => fileRows(entries, open, filter), [entries, open, filter])
  const scroller = useRef<HTMLDivElement>(null)
  // oxlint-disable-next-line react/incompatible-library -- The virtualizer is read only here, never passed down.
  const list = useVirtualizer({ count: rows.length, getScrollElement: () => scroller.current, estimateSize: () => ROW, overscan: 12 })
  const listing = pages?.at(-1)?.state

  const toggle = (path: string) => {
    const next = new Set(open)
    if (!next.delete(path)) next.add(path)
    onState({ ...state, chosen: path, open: [...next] })
  }
  const at = rows.findIndex(row => row.entry.path === state.chosen)
  const placed = useRef(false)
  useEffect(() => {
    if (placed.current || at < 0) return
    placed.current = true
    list.scrollToIndex(at, { align: 'center' })
  }, [at, list])
  useEffect(() => { if (focus) scroller.current?.focus() }, [focus])

  /** A folder left out for what it holds has nothing to open. */
  const openable = (entry: InventoryEntry) => entry.kind !== 'directory' && entry.excluded_reason !== 'dependencies'
  const move = (index: number) => {
    const row = rows[Math.max(0, Math.min(rows.length - 1, index))]
    if (row === undefined) return
    placed.current = true
    onState({ ...state, chosen: row.entry.path })
    list.scrollToIndex(rows.indexOf(row))
  }
  const keyDown = (event: KeyboardEvent) => {
    const row = rows[at]
    const isOpen = row?.folder === true && open.has(row.entry.path)
    const [inwards, outwards] = direction === 'rtl' ? ['ArrowLeft', 'ArrowRight'] : ['ArrowRight', 'ArrowLeft']
    const press = event.key === 'Enter' || event.key === ' '
    if (event.key === 'ArrowDown') move(at + 1)
    else if (event.key === 'ArrowUp') move(at - 1)
    else if (event.key === 'Home') move(0)
    else if (event.key === 'End') move(rows.length - 1)
    else if (row?.folder && (press || (event.key === inwards && !isOpen) || (event.key === outwards && isOpen))) toggle(row.entry.path)
    else if (press && row !== undefined && openable(row.entry)) onOpen(row.entry.path)
    else return
    event.preventDefault()
  }
  const selected = rows[at]
  const excluded = (reason: string) => {
    const known = EXCLUDED.find(entry => entry === reason)
    return known === undefined ? reason : t(known)
  }

  return (
    <section data-files-panel aria-label={t('projectFiles')} className="flex min-h-0 flex-1 flex-col">
      <div className="flex items-center gap-1.5 p-2.5">
        <div className="relative flex-1">
          <Search aria-hidden className="pointer-events-none absolute start-2.5 top-1/2 size-3.5 -translate-y-1/2 text-faint-foreground" />
          <input type="search" aria-label={t('filterFiles')} placeholder={t('filterFiles')} value={filter} onChange={event => onFilter(event.target.value)}
            className="h-8 w-full rounded-lg border border-input bg-input-background ps-8 pe-2 text-xs outline-none placeholder:text-faint-foreground focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50" />
        </div>
        <Button variant="ghost" size="icon-sm" aria-label={t('readAgain')} title={t('readAgain')} disabled={refresh.isPending} onClick={() => refresh.mutate()}>
          <RefreshCw aria-hidden className={cn(refresh.isPending && 'motion-safe:animate-spin')} />
        </Button>
      </div>
      {unsaved.length > 0 && <section aria-label={t('unsavedFiles')} className="border-b border-border/70 px-2.5 pb-2">
        <h3 className="px-1 pb-1 text-xs font-semibold text-warning">{t('unsavedFiles')}</h3>
        <ul className="max-h-36 overflow-y-auto">
          {unsaved.map(path => <li key={path}>
            <button type="button" onClick={() => onOpen(path)}
              className="flex w-full items-center gap-1.5 rounded-md px-1 py-1 text-start outline-none hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring">
              <FilePen aria-hidden className="size-4 shrink-0 text-warning" />
              <bdi dir="ltr" className="min-w-0 truncate font-mono text-xs">{path}</bdi>
            </button>
          </li>)}
        </ul>
      </section>}
      {(files.error ?? refresh.error) !== null && <div className="px-3 pb-2"><ErrorLine error={(files.error ?? refresh.error)!} onRetry={() => void files.refetch()} /></div>}
      {files.isPending && <SkeletonContent label={t('readingFiles')} className="px-3" />}
      {pages !== undefined && rows.length === 0 && <p className="px-4 py-2 text-sm text-muted-foreground">
        {filter.trim() !== '' ? t('noFile') : listing === 'indexing' ? t('readingFolder') : listing === 'missing' ? t('folderGone') : t('folderEmpty')}
      </p>}
      <div ref={scroller} data-file-list role="tree" aria-label={t('files')} tabIndex={0} onKeyDown={keyDown} aria-activedescendant={selected && `file-${at}`}
        className="min-h-0 flex-1 overflow-y-auto px-1.5 py-1 outline-none focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset">
        <div style={{ height: list.getTotalSize() }} className="relative">
          {list.getVirtualItems().map(({ index, start }) => {
            const { entry, name, depth, folder } = rows[index]!
            const isOpen = folder && open.has(entry.path)
            const chosen = index === at
            const Icon = folder ? isOpen ? FolderOpen : Folder : entry.language !== null ? FileCode2 : File
            return (
              <div key={entry.path} id={`file-${index}`} role="treeitem" aria-level={depth + 1} aria-expanded={folder ? isOpen : undefined}
                aria-selected={chosen} title={entry.path}
                onClick={() => {
                  if (folder) toggle(entry.path)
                  else if (openable(entry)) onOpen(entry.path)
                  else onState({ ...state, chosen: entry.path })
                }}
                style={{ top: start, height: ROW, paddingInlineStart: 6 + depth * 14 }}
                className={cn('absolute inset-x-0 flex cursor-pointer items-center gap-1.5 rounded-md pe-2 text-[13px]',
                  chosen ? 'bg-accent text-accent-foreground' : 'hover:bg-muted', entry.kind === 'excluded' && 'text-faint-foreground')}>
                <ChevronRight aria-hidden className={cn('size-3.5 shrink-0 text-faint-foreground transition-transform', isOpen ? 'rotate-90' : 'rtl:-scale-x-100', !folder && 'invisible')} />
                <Icon aria-hidden className={cn('size-4 shrink-0', folder ? 'text-accent-line/80' : 'text-muted-foreground')} />
                <bdi dir="ltr" className="truncate">{name}</bdi>
                {unsaved.includes(entry.path) && <span role="img" aria-label={t('notSaved')} title={t('notSaved')} className="size-1.5 shrink-0 rounded-full bg-warning" />}
                {entry.excluded_reason !== null && <span className="ms-auto shrink-0 text-2xs">{excluded(entry.excluded_reason)}</span>}
              </div>
            )
          })}
        </div>
      </div>
      {hasNextPage && !readOn && <button type="button" disabled={isFetchingNextPage} onClick={() => void fetchNextPage()}
        className="border-t border-border/70 px-4 py-2 text-xs font-medium text-accent-line hover:bg-muted">
        {isFetchingNextPage ? t('readingMore') : t('readMore', { n: entries.length })}
      </button>}
      {selected !== undefined && !selected.folder && (
        <footer className="flex items-center gap-1 border-t border-border/70 px-3 py-1.5">
          <bdi dir="ltr" className="min-w-0 flex-1 truncate font-mono text-xs text-muted-foreground">{selected.entry.path}</bdi>
          <CopyButton text={selected.entry.path} size="icon-xs" label={t('copyPath')} />
          <WhatForLink projectId={projectId} path={selected.entry.path} />
        </footer>
      )}
    </section>
  )
}
