// One job: the side panel's state for the page that is open: which tabs, which one shows, and what each keeps.
import { useQuery } from '@tanstack/react-query'
import { useParams } from '@tanstack/react-router'
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { projectsQuery } from '@/api/projects'
import { threadQuery, threadsQuery } from '@/api/threads'
import type { FileView } from '@/app/editor'
import { type FileOpener, FileOpenerContext, type FilePlace } from '../open-file'
import { filesState } from './files-state'
import { layoutOf, type PanelLayout, useLayouts } from './layouts'
import type { PanelContext } from './panel'
import { type ConversationActions, type Panels, PanelsContext } from './panels-context'
import { PANELS } from './registry'
import { UnsavedNotice } from './unsaved-notice'

/** Where the person was when they opened a file. */
interface Origin {
  readonly path: string
  /** What was pressed; null for the file list, which is drawn again. */
  readonly element: Element | null
  /** The tab that was in front; null when the panel was closed. */
  readonly tab: string | null
}
const LIST = '[data-file-list]'

/** `narrow` comes from the frame that measures the page. */
export function PanelsProvider({ narrow, startProject, children }: {
  narrow: boolean
  /** The project of a page whose address names none: the new session at `/`. */
  startProject?: string
  children: ReactNode
}) {
  const { projectId = startProject, threadId } = useParams({ strict: false })
  const project = useQuery(projectsQuery).data?.find(entry => entry.id === projectId)
  const listed = useQuery({ ...threadsQuery(projectId ?? ''), enabled: projectId !== undefined && threadId !== undefined })
    .data?.find(entry => entry.id === threadId)
  const alone = useQuery({ ...threadQuery(threadId ?? ''), enabled: false }).data
  const thread = listed ?? alone
  const context = useMemo<PanelContext | undefined>(
    () => project === undefined ? undefined : { projectId: project.id, project, threadId, thread },
    [project, threadId, thread],
  )
  const home = `project:${projectId ?? ''}`
  const session = threadId !== undefined ? `thread:${threadId}` : home
  const { layouts, change: changeLayout } = useLayouts()
  const change = useCallback((next: (layout: PanelLayout) => PanelLayout) => changeLayout(session, home, next), [changeLayout, session, home])
  // On a narrow page the panel covers everything, so it opens when asked and never by itself.
  const [shownNarrow, setShownNarrow] = useState<string | null>(null)
  const saved = layoutOf(layouts, session, home)
  const offered = useMemo(() => context === undefined ? [] : PANELS.filter(panel => panel.available(context)), [context])
  const layout = useMemo<PanelLayout>(() => {
    const tabs = saved.tabs.filter(id => offered.some(panel => panel.id === id))
    return { ...saved, tabs, active: saved.active !== null && tabs.includes(saved.active) ? saved.active : tabs[0] ?? null,
      open: offered.length > 0 && (narrow ? shownNarrow === session : saved.open) }
  }, [saved, offered, narrow, shownNarrow, session])

  const toggleRef = useRef<HTMLButtonElement | null>(null)
  const conversation = useRef<ConversationActions | null>(null)
  const offerConversation = useCallback((actions: ConversationActions) => {
    conversation.current = actions
    return () => { if (conversation.current === actions) conversation.current = null }
  }, [])
  const [slots, setSlots] = useState<Record<string, HTMLElement | null>>({})
  const setSlot = useCallback((id: string, slot: HTMLElement | null) => {
    setSlots(current => current[id] === slot ? current : { ...current, [id]: slot })
  }, [])

  const setOpen = useCallback((open: boolean) => {
    if (narrow) setShownNarrow(open ? session : null)
    else change(current => current.open === open ? current : { ...current, open })
  }, [narrow, session, change])
  const show = useCallback((id: string, next?: (state: unknown) => unknown) => {
    if (narrow) setShownNarrow(session)
    change(current => ({
      open: narrow ? current.open : true, active: id,
      tabs: current.tabs.includes(id) ? current.tabs : [...current.tabs, id],
      state: next === undefined ? current.state : { ...current.state, [id]: next(current.state[id]) },
    }))
  }, [narrow, session, change])
  const open = useCallback((id: string, state?: unknown) => show(id, state === undefined ? undefined : () => state), [show])
  const closeTab = useCallback((id: string) => {
    change(current => {
      const at = current.tabs.indexOf(id)
      const tabs = current.tabs.filter(tab => tab !== id)
      const { [id]: _, ...state } = current.state
      return { ...current, tabs, state, active: current.active === id ? tabs[Math.min(at, tabs.length - 1)] ?? null : current.active }
    })
  }, [change])
  const setState = useCallback((id: string, state: unknown) => {
    change(current => ({ ...current, state: { ...current.state, [id]: state } }))
  }, [change])
  const close = useCallback(() => {
    setOpen(false)
    // The button is back on screen only after the panel has let go of a narrow page.
    requestAnimationFrame(() => toggleRef.current?.focus())
  }, [setOpen])
  const toggle = useCallback(() => setOpen(!layout.open), [setOpen, layout.open])

  const file = layout.active === 'files' && layout.open ? filesState(layout.state.files).file : undefined
  const shown = useRef<string | null>(null)
  useEffect(() => { shown.current = layout.open ? layout.active : null }, [layout.open, layout.active])
  const origin = useRef<Origin | null>(null)
  const [arrived, setArrived] = useState<number | null>(null)
  // Another page has another row to go back to, and coming back later opens nothing anew.
  useEffect(() => () => { origin.current = null; setArrived(null) }, [session])
  const fileShown = file !== undefined
  const openFile = useCallback((place: FilePlace, view?: FileView) => {
    const at = Date.now()
    // A file opened from beside an open one goes back to where the first was opened from.
    const tab = fileShown && origin.current !== null ? origin.current.tab : shown.current
    const element = document.activeElement
    origin.current = { path: place.path, element: element?.closest('[data-files-panel]') != null ? null : element, tab }
    setArrived(at)
    show('files', state => ({ ...filesState(state), chosen: place.path, file: { ...place, view, at } }))
  }, [fileShown, show])
  const closeFile = useCallback(() => {
    const from = origin.current
    origin.current = null
    setArrived(null)
    change(current => ({
      ...current, active: from?.tab != null && current.tabs.includes(from.tab) ? from.tab : 'files',
      state: { ...current.state, files: { ...filesState(current.state.files), file: undefined } },
    }))
    if (from?.tab === null) setOpen(false)
    focusAgain(from)
  }, [change, setOpen])
  const directory = project?.assistant === false ? project.directory : null
  const opener = useMemo<FileOpener | null>(() => directory == null ? null : { directory, open: openFile }, [directory, openFile])

  const available = offered.length > 0
  useEffect(() => {
    if (!available) return
    const keydown = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.altKey && event.code === 'KeyB') { event.preventDefault(); toggle() }
    }
    window.addEventListener('keydown', keydown)
    return () => window.removeEventListener('keydown', keydown)
  }, [available, toggle])

  const value = useMemo<Panels>(
    () => ({ context, offered: offered.filter(panel => panel.transient !== true), layout, narrow, open, openFile, closeFile, arrived, closeTab, setState, toggle, close, toggleRef, conversation, offerConversation, slots, setSlot }),
    [context, offered, layout, narrow, open, openFile, closeFile, arrived, closeTab, setState, toggle, close, offerConversation, slots, setSlot],
  )
  return (
    <PanelsContext.Provider value={value}>
      <FileOpenerContext.Provider value={opener}>
        {children}
        <UnsavedNotice projectId={projectId} path={file?.path} low={narrow && layout.open} onOpen={openFile} />
      </FileOpenerContext.Provider>
    </PanelsContext.Provider>
  )
}

/** Puts the keyboard back on the row a file was opened from. The row can be drawn again a moment later. */
function focusAgain(from: Origin | null, tries = 20) {
  requestAnimationFrame(() => {
    const element = from?.element ?? null
    const target = element === null ? document.querySelector(LIST)
      : element.isConnected && element !== document.body ? element
        : document.querySelector(`[data-file-row="${CSS.escape(from!.path)}"]`) ?? (tries === 0 ? document.querySelector(LIST) : null)
    if (target instanceof HTMLElement) target.focus()
    else if (tries > 0) focusAgain(from, tries - 1)
  })
}
