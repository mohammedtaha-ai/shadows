// One job: the side panel's layout of each session, kept in this browser.
import { useCallback, useEffect, useState } from 'react'
import { PANELS } from './registry'

export interface PanelLayout {
  readonly open: boolean
  readonly tabs: readonly string[]
  readonly active: string | null
  readonly state: Readonly<Record<string, unknown>>
}
type Layouts = Readonly<Record<string, PanelLayout>>

const KEY = 'shadows.panels'
const KEPT = 80
const CLOSED: PanelLayout = { open: false, tabs: [], active: null, state: {} }

function readLayout(value: unknown): PanelLayout | null {
  if (typeof value !== 'object' || value === null) return null
  const { open, tabs, active, state } = value as Record<string, unknown>
  if (!Array.isArray(tabs) || !tabs.every(tab => typeof tab === 'string')) return null
  return {
    open: open === true, tabs, active: typeof active === 'string' && tabs.includes(active) ? active : tabs[0] ?? null,
    state: typeof state === 'object' && state !== null ? state as Record<string, unknown> : {},
  }
}

function read(): Layouts {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(KEY) ?? '{}')
    if (typeof saved !== 'object' || saved === null) return {}
    return Object.fromEntries(Object.entries(saved).flatMap(([key, value]) => {
      const layout = readLayout(value)
      return layout === null ? [] : [[key, layout]]
    }))
  } catch { return {} }
}

/** A transient tab shows something the page held in memory, so a reload has nothing to fill it with. */
function lasting(layout: PanelLayout): PanelLayout {
  const kept = (id: string) => PANELS.find(panel => panel.id === id)?.transient !== true
  const tabs = layout.tabs.filter(kept)
  return { ...layout, tabs, active: layout.active !== null && kept(layout.active) ? layout.active : tabs[0] ?? null,
    open: layout.open && tabs.length > 0 }
}

/** A session that was never given a layout stands as its project's pages do. */
export const layoutOf = (layouts: Layouts, key: string, project: string): PanelLayout => layouts[key] ?? layouts[project] ?? CLOSED

export function useLayouts() {
  const [layouts, setLayouts] = useState(read)
  useEffect(() => {
    try {
      const newest = Object.entries(layouts).slice(-KEPT).map(([key, layout]) => [key, lasting(layout)])
      localStorage.setItem(KEY, JSON.stringify(Object.fromEntries(newest)))
    } catch { /* Without storage the layouts last until the reload. */ }
  }, [layouts])
  const change = useCallback((key: string, project: string, next: (layout: PanelLayout) => PanelLayout) => {
    setLayouts(current => {
      const before = layoutOf(current, key, project)
      const after = next(before)
      if (after === before) return current
      // The session used last is written last, so the oldest is the one forgotten.
      const { [key]: _, ...rest } = current
      return { ...rest, [key]: after }
    })
  }, [])
  return { layouts, change }
}
