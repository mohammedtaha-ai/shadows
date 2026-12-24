// One job: the theme's galaxy colours as numbers the scene can draw with, read again when the theme changes.

import { useEffect, useState } from 'react'
import type { GalaxyState } from '@/api/galaxy'
import { STATES } from './model'

export type Colors = { states: Record<GalaxyState, string>; accent: string; ink: string; sky: string; light: boolean }

function read(): Colors {
  const style = getComputedStyle(document.documentElement)
  const value = (name: string) => style.getPropertyValue(name).trim() || '#888888'
  return {
    states: Object.fromEntries(STATES.map(state => [state, value(`--galaxy-${state}`)])) as Record<GalaxyState, string>,
    accent: value('--palette-accent-line'),
    ink: value('--palette-text'),
    sky: value('--galaxy-sky'),
    light: style.colorScheme.includes('light'),
  }
}

export function useColors(): Colors {
  const [colors, setColors] = useState(read)
  useEffect(() => {
    const apply = () => setColors(read())
    apply()
    const watcher = new MutationObserver(apply)
    watcher.observe(document.documentElement, { attributes: true, attributeFilter: ['class', 'data-theme', 'style'] })
    return () => watcher.disconnect()
  }, [])
  return colors
}
