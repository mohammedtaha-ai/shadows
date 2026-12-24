// One job: where this window's daemon is, and putting this browser's own layout back as it began.
import { useState } from 'react'
import { DAEMON_URL } from '@/api/projects'
import { CopyButton } from '@/app/copy-button'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { settingsMessages } from '../messages'

// The layout this browser remembers, key by key; pinned and archived conversations are the person's choices and stay.
const LAYOUT = ['shadows.panels', 'shadows.sidebar.collapsed', 'shadows.sidebar.open-projects', 'shadows.workspace.last.']

export function AdvancedSection() {
  const t = useMessages(settingsMessages)
  const [done, setDone] = useState(false)
  const reset = () => {
    try {
      for (const key of Object.keys(localStorage)) if (LAYOUT.some(prefix => key.startsWith(prefix))) localStorage.removeItem(key)
    } catch { /* Nothing was kept. */ }
    setDone(true)
  }
  return (
    <div className="divide-y divide-border">
      <section className="space-y-2 pb-5">
        <h3 className="text-sm font-medium">{t('daemon')}</h3>
        <p className="text-sm text-muted-foreground">{t('daemonAbout')}</p>
        <p className="flex items-center gap-1 font-mono text-sm rtl:justify-end" dir="ltr">{DAEMON_URL}<CopyButton text={DAEMON_URL} size="icon-xs" /></p>
      </section>
      <section className="space-y-2 pt-5">
        <h3 className="text-sm font-medium">{t('layout')}</h3>
        <p className="text-sm text-muted-foreground">{t('layoutAbout')}</p>
        {done ? <Button size="sm" variant="outline" onClick={() => window.location.reload()}>{t('layoutReload')}</Button>
          : <Button size="sm" variant="outline" onClick={reset}>{t('layoutReset')}</Button>}
      </section>
    </div>
  )
}
