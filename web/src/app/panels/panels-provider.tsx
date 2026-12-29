// One job: the side panel's state for the page that is open: which tabs, which one shows, and what each keeps.
import { useQuery } from '@tanstack/react-query'
import { useParams } from '@tanstack/react-router'
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { projectsQuery } from '@/api/projects'
import { threadQuery, threadsQuery } from '@/api/threads'
import { CLOSED, type PanelLayout, useLayouts } from './layouts'
import type { PanelContext } from './panel'
import { type ConversationActions, type Panels, PanelsContext } from './panels-context'
import { PANELS } from './registry'

/** `narrow` comes from the frame that measures the page. */
export function PanelsProvider({ narrow, children }: { narrow: boolean; children: ReactNode }) {
  const { projectId, threadId } = useParams({ strict: false })
  const project = useQuery(projectsQuery).data?.find(entry => entry.id === projectId)
  const listed = useQuery({ ...threadsQuery(projectId ?? ''), enabled: projectId !== undefined && threadId !== undefined })
    .data?.find(entry => entry.id === threadId)
  const alone = useQuery({ ...threadQuery(threadId ?? ''), enabled: false }).data
  const thread = listed ?? alone
  const context = useMemo<PanelContext | undefined>(
    () => project === undefined ? undefined : { projectId: project.id, project, threadId, thread },
    [project, threadId, thread],
  )
  const session = threadId !== undefined ? `thread:${threadId}` : `project:${projectId ?? ''}`
  const { layouts, change } = useLayouts()
  // On a narrow page the panel covers everything, so it opens when asked and never by itself.
  const [shownNarrow, setShownNarrow] = useState<string | null>(null)
  const saved = layouts[session] ?? CLOSED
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
    else change(session, current => current.open === open ? current : { ...current, open })
  }, [narrow, session, change])
  const open = useCallback((id: string, state?: unknown) => {
    if (narrow) setShownNarrow(session)
    change(session, current => ({
      open: narrow ? current.open : true, active: id,
      tabs: current.tabs.includes(id) ? current.tabs : [...current.tabs, id],
      state: state === undefined ? current.state : { ...current.state, [id]: state },
    }))
  }, [narrow, session, change])
  const closeTab = useCallback((id: string) => {
    change(session, current => {
      const at = current.tabs.indexOf(id)
      const tabs = current.tabs.filter(tab => tab !== id)
      const { [id]: _, ...state } = current.state
      return { ...current, tabs, state, active: current.active === id ? tabs[Math.min(at, tabs.length - 1)] ?? null : current.active }
    })
  }, [session, change])
  const setState = useCallback((id: string, state: unknown) => {
    change(session, current => ({ ...current, state: { ...current.state, [id]: state } }))
  }, [session, change])
  const close = useCallback(() => {
    setOpen(false)
    // The button is back on screen only after the panel has let go of a narrow page.
    requestAnimationFrame(() => toggleRef.current?.focus())
  }, [setOpen])
  // The first time a session's panel is asked for, it shows what is going on.
  const first = layouts[session] === undefined && offered.some(panel => panel.id === 'activity')
  const toggle = useCallback(() => {
    if (first && !layout.open) open('activity')
    else setOpen(!layout.open)
  }, [first, open, setOpen, layout.open])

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
    () => ({ context, offered: offered.filter(panel => panel.transient !== true), layout, narrow, open, closeTab, setState, toggle, close, toggleRef, conversation, offerConversation, slots, setSlot }),
    [context, offered, layout, narrow, open, closeTab, setState, toggle, close, offerConversation, slots, setSlot],
  )
  return <PanelsContext.Provider value={value}>{children}</PanelsContext.Provider>
}
