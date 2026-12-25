// One job: saying, when a file with unsaved text leaves the page, that its text is kept and not saved.
import { useQueryClient } from '@tanstack/react-query'
import { cn } from 'cn'
import { X } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { projectFileQuery } from '@/api/code'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { fileEdit, useFileEdit } from '../kept-edits'
import type { FilePlace } from '../open-file'
import { panelsMessages } from './messages'

const SHOWN_MS = 12_000

/** `path` is the file shown now, of `projectId`; undefined while none is. `low` keeps it off the top of a
 * page whose panel is all there is to see. */
export function UnsavedNotice({ projectId, path, low, onOpen }: {
  projectId: string | undefined
  path: string | undefined
  low: boolean
  onOpen: (place: FilePlace) => void
}) {
  const t = useMessages(panelsMessages)
  const cache = useQueryClient()
  const [left, setLeft] = useState<{ readonly projectId: string; readonly path: string } | null>(null)
  // Each text is told of once: going from tab to tab with it says nothing new.
  const told = useRef(new Map<string, string>())
  useEffect(() => {
    if (projectId === undefined || path === undefined) return
    const texts = told.current
    return () => {
      // The disk's own spelling names the record.
      const real = cache.getQueryData(projectFileQuery(projectId, path).queryKey)?.path ?? path
      const text = fileEdit(projectId, real).edit?.text
      const key = JSON.stringify([projectId, real])
      if (text === undefined || texts.get(key) === text) return
      texts.set(key, text)
      setLeft({ projectId, path: real })
    }
  }, [cache, projectId, path])
  useEffect(() => {
    if (left === null) return
    const timer = setTimeout(() => setLeft(null), SHOWN_MS)
    return () => clearTimeout(timer)
  }, [left])
  const { edit, kept } = useFileEdit(left?.projectId ?? '', left?.path ?? '')
  const shown = left !== null && edit !== null && !(left.projectId === projectId && left.path === path) ? left : null
  return (
    <div role="status" className={cn('pointer-events-none fixed inset-x-0 z-40 flex justify-center px-4', low ? 'bottom-14' : 'top-14')}>
      {shown !== null && (
        <div className="pointer-events-auto flex max-w-md items-center gap-2 rounded-xl border border-border bg-popover py-2 ps-3.5 pe-2 text-sm text-popover-foreground shadow-lg">
          <p className="min-w-0"><bdi dir="ltr" className="font-mono text-xs break-all">{shown.path}</bdi>: {t(kept ? 'leftUnsaved' : 'leftNotKept')}</p>
          {shown.projectId === projectId && <Button size="sm" variant="outline" onClick={() => { setLeft(null); onOpen({ path: shown.path }) }}>{t('openAgain')}</Button>}
          <Button size="icon-sm" variant="ghost" aria-label={t('dismiss')} title={t('dismiss')} onClick={() => setLeft(null)}><X aria-hidden /></Button>
        </div>
      )}
    </div>
  )
}
