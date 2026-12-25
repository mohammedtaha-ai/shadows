// One job: the list of every key the app answers.
import { useRef } from 'react'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { Ltr, useMessages } from '@/i18n'
import { type ShortcutGroup, type ShortcutName, SHORTCUTS } from './keys'
import { shortcutMessages } from './messages'

export function ShortcutsDialog({ open, onOpenChange }: { open: boolean; onOpenChange: (open: boolean) => void }) {
  const t = useMessages(shortcutMessages)
  const box = useRef<HTMLDivElement>(null)
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      {/* The list may be longer than the window: with the keyboard on it, the arrows scroll it. */}
      <DialogContent className="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-md" initialFocus={box}>
        <div ref={box} tabIndex={-1} className="space-y-5 outline-none">
          <div className="space-y-2 pe-8">
            <DialogTitle>{t('title')}</DialogTitle>
            <DialogDescription className="text-xs text-muted-foreground">{t('about')}</DialogDescription>
          </div>
          {(Object.keys(SHORTCUTS) as ShortcutGroup[]).map(group => (
            <section key={group} aria-label={t(group)} className="space-y-1">
              <h3 className="text-xs font-medium text-muted-foreground">{t(group)}</h3>
              <dl className="divide-y divide-border">
                {(Object.entries(SHORTCUTS[group]) as [ShortcutName, string][]).map(([name, keys]) => (
                  <div key={name} className="flex items-center justify-between gap-3 py-1.5">
                    <dt>{t(name)}</dt>
                    <dd><Keys keys={keys} /></dd>
                  </div>
                ))}
              </dl>
            </section>
          ))}
        </div>
      </DialogContent>
    </Dialog>
  )
}

function Keys({ keys }: { keys: string }) {
  return (
    <Ltr>
      <span className="inline-flex gap-1">
        {keys.split('+').map(key => (
          <kbd key={key} className="rounded border border-border bg-muted px-1.5 py-0.5 font-mono text-2xs text-muted-foreground">{key}</kbd>
        ))}
      </span>
    </Ltr>
  )
}
