// One job: the last question before a decision on a work: what it does, what went wrong with it, and its two buttons.

import type { ReactNode, RefObject } from 'react'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { useMessages } from '@/i18n'
import { actionMessages } from './action-messages'

export function DecisionDialog({ open, title, about, children, confirm, confirming, pending, blocked = false, danger = false, wide = false, home, onConfirm, onClose }: {
  open: boolean
  title: string
  about: string
  children?: ReactNode
  /** The button's words, and what they turn into while it works; none when there is nothing to confirm. */
  confirm?: string
  confirming?: string
  pending: boolean
  blocked?: boolean
  danger?: boolean
  wide?: boolean
  /** Where the keyboard goes when the button that opened this is gone. */
  home: RefObject<HTMLElement | null>
  onConfirm: () => void
  onClose: () => void
}) {
  const t = useMessages(actionMessages)
  return (
    <Dialog open={open} onOpenChange={next => { if (!next) onClose() }}>
      <DialogContent className={wide ? 'max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-2xl' : 'max-h-[calc(100dvh-2rem)] overflow-y-auto'}
        finalFocus={() => {
          // The page may have dropped the button that opened this by the time the dialog has gone.
          setTimeout(() => {
            const at = document.activeElement
            if (at === null || at === document.body || at.matches(':disabled')) home.current?.focus()
          })
          return true
        }}>
        <DialogHeader className="pe-8">
          <DialogTitle className="leading-snug">{title}</DialogTitle>
          <DialogDescription>{about}</DialogDescription>
        </DialogHeader>
        {children}
        <DialogFooter>
          <Button type="button" variant="outline" onClick={onClose}>{t(confirm === undefined ? 'close' : 'cancel')}</Button>
          {confirm !== undefined && <Button type="button" variant={danger ? 'destructive' : 'default'} disabled={pending || blocked} onClick={onConfirm}>
            {pending ? confirming : confirm}</Button>}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
