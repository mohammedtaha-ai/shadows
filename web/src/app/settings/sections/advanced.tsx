// One job: where this window's daemon is, and putting this browser's own layout back as it began.
import { useState } from 'react'
import { DAEMON_URL } from '@/api/projects'
import { CopyButton } from '@/app/copy-button'
import { Button } from '@/components/ui/button'

// The layout this browser remembers; pinned and put-away conversations are the person's choices and stay.
const LAYOUT = ['shadows.panels', 'shadows.sidebar.', 'shadows.area.', 'shadows.workspace.last.']

export function AdvancedSection() {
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
        <h3 className="text-sm font-medium">Daemon</h3>
        <p className="text-sm text-muted-foreground">This window talks to the Shadows daemon at this address. Agents outside Shadows reach its MCP server there too.</p>
        <p className="flex items-center gap-1 font-mono text-sm" dir="ltr">{DAEMON_URL}<CopyButton text={DAEMON_URL} size="icon-xs" /></p>
      </section>
      <section className="space-y-2 pt-5">
        <h3 className="text-sm font-medium">Window layout</h3>
        <p className="text-sm text-muted-foreground">Forgets the open side panels, their width and the folded lists. Your projects and conversations are not touched.</p>
        {done ? <Button size="sm" variant="outline" onClick={() => window.location.reload()}>Reload to finish</Button>
          : <Button size="sm" variant="outline" onClick={reset}>Reset the layout</Button>}
      </section>
    </div>
  )
}
