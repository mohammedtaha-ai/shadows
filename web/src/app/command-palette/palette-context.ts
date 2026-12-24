import { createContext, useContext } from 'react'

export const PaletteContext = createContext<{ open: boolean; setOpen: (open: boolean) => void } | null>(null)

export function usePalette() {
  const value = useContext(PaletteContext)
  if (value === null) throw new Error('the command palette is used outside the shell')
  return value
}

export function useOpenPalette(): () => void {
  const { setOpen } = usePalette()
  return () => setOpen(true)
}
