// One job: whether the command palette is open and with which words, and the key that opens it from anywhere.
import { useEffect, useMemo, useState, type ReactNode } from 'react'
import { PaletteContext } from './palette-context'

export function CommandPaletteProvider({ children }: { children: ReactNode }) {
  const [state, setState] = useState({ open: false, first: '' })
  useEffect(() => {
    const keydown = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey || event.code !== 'KeyK') return
      event.preventDefault()
      setState(current => ({ open: !current.open, first: '' }))
    }
    window.addEventListener('keydown', keydown)
    return () => window.removeEventListener('keydown', keydown)
  }, [])
  const value = useMemo(() => ({ ...state, setOpen: (open: boolean, first = '') => setState({ open, first }) }), [state])
  return <PaletteContext.Provider value={value}>{children}</PaletteContext.Provider>
}
