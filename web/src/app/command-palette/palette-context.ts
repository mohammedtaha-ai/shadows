import { createContext, useContext } from 'react'

interface PaletteState {
  open: boolean
  /** The words it opens with. */
  first: string
  setOpen: (open: boolean, first?: string) => void
}

export const PaletteContext = createContext<PaletteState | null>(null)

export function usePalette() {
  const value = useContext(PaletteContext)
  if (value === null) throw new Error('the command palette is used outside the shell')
  return value
}

/** Opens the palette, already searching for `words` when some are given. */
export function useOpenPalette(): (words?: string) => void {
  const { setOpen } = usePalette()
  return words => setOpen(true, words)
}
