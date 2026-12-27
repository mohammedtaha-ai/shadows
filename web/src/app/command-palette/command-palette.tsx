// One job: the palette's dialog. What it lists is fetched the first time it is opened.
import { tr } from '@/i18n'
import { type ComponentType, useEffect, useState } from 'react'
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import { usePalette } from './palette-context'

export function CommandPalette() {
  const { open, setOpen } = usePalette()
  const [Palette, setPalette] = useState<ComponentType<{ onDone: () => void }>>()
  useEffect(() => {
    if (open && !Palette) void import('./palette').then(m => setPalette(() => m.Palette))
  }, [open, Palette])
  // The dialog opens with its list in it, never as an empty box first.
  return (
    <Dialog open={open && Palette !== undefined} onOpenChange={setOpen}>
      <DialogContent showCloseButton={false} className="top-[12dvh] flex max-h-[min(30rem,76dvh)] translate-y-0 flex-col gap-0 overflow-hidden p-0 sm:max-w-xl">
        <DialogTitle className="sr-only">{tr('commandPalette.goToAnything')}</DialogTitle>
        {open && Palette && <Palette onDone={() => setOpen(false)} />}
      </DialogContent>
    </Dialog>
  )
}
