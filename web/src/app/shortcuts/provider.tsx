// One job: answering the keys that lead to what waits, from any page.
import { useNavigate } from '@tanstack/react-router'
import { type ReactNode, useEffect, useMemo, useRef, useState } from 'react'
import { useNextWaiting } from './next-waiting'
import { type ShortcutActions, ShortcutsContext } from './shortcuts-context'
import { ShortcutsDialog } from './shortcuts-dialog'
import { taken, writing } from './writing'

export function ShortcutsProvider({ children }: { children: ReactNode }) {
  const [open, setOpen] = useState(false)
  const navigate = useNavigate()
  const next = useNextWaiting()
  const latest = useRef({ next, navigate })
  useEffect(() => { latest.current = { next, navigate } })
  const actions = useMemo((): ShortcutActions => ({
    next: () => latest.current.next(),
    today: () => { void latest.current.navigate({ to: '/today' }) },
    list: () => setOpen(true),
  }), [])

  useEffect(() => {
    const keydown = (event: KeyboardEvent) => {
      const action = actionOf(event)
      if (action === null || event.defaultPrevented || event.repeat || event.isComposing || taken()) return
      const at = writing(event.target)
      if (at === 'yes' || (at === 'empty' && action === 'list')) return
      event.preventDefault()
      actions[action]()
    }
    window.addEventListener('keydown', keydown)
    return () => window.removeEventListener('keydown', keydown)
  }, [actions])

  return (
    <ShortcutsContext.Provider value={actions}>
      {children}
      <ShortcutsDialog open={open} onOpenChange={setOpen} />
    </ShortcutsContext.Provider>
  )
}

/** By the key's place, as an Arabic keyboard writes another letter there. `?` moves between layouts, so its
 * sign counts too. */
function actionOf(event: KeyboardEvent): keyof ShortcutActions | null {
  if (event.ctrlKey || event.metaKey) return null
  if (event.altKey) {
    // On a Mac, Option writes a sign: `Dead` begins one.
    if (event.shiftKey || event.key === 'Dead') return null
    return event.code === 'KeyN' ? 'next' : event.code === 'KeyY' ? 'today' : null
  }
  return event.key === '?' || event.key === '؟' || (event.shiftKey && event.code === 'Slash') ? 'list' : null
}
