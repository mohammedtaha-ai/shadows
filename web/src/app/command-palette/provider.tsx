// One job: whether the command palette is open, and the key that opens it from anywhere.
import { useEffect, useMemo, useState, type ReactNode } from 'react'
import { PaletteContext } from './palette-context'

export function CommandPaletteProvider({ children }: { children: ReactNode }) {
  const [open, setOpen] = useState(false)
  useEffect(() => {
    const keydown = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey || event.code !== 'KeyK') return
      event.preventDefault()
      setOpen(current => !current)
    }
    window.addEventListener('keydown', keydown)
    return () => window.removeEventListener('keydown', keydown)
  }, [])
  const value = useMemo(() => ({ open, setOpen }), [open])
  return <PaletteContext.Provider value={value}>{children}</PaletteContext.Provider>
}
