import { useEffect, useRef, useState } from 'react'
import { getDesktopPreferences, setDesktopPreferences, type DesktopPreferences } from '@/desktop'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { codeMessages } from './code-messages'

export function DesktopPreferencesControls() {
  const t = useMessages(codeMessages)
  const [preferences, setPreferences] = useState<DesktopPreferences | null>(null)
  const [busy, setBusy] = useState(true)
  const [readFailed, setReadFailed] = useState(false)
  const [changeFailed, setChangeFailed] = useState(false)
  const generation = useRef(0)
  const locked = useRef(true)

  async function readActual(owner: number) {
    try {
      const actual = await getDesktopPreferences()
      if (generation.current === owner) { setPreferences(actual); setReadFailed(false) }
    } catch { if (generation.current === owner) setReadFailed(true) }
  }
  useEffect(() => {
    const owner = ++generation.current
    void readActual(owner).finally(() => { if (generation.current === owner) { locked.current = false; setBusy(false) } })
    return () => { generation.current = owner + 1 }
  }, [])
  async function retry() {
    if (locked.current) return
    const owner = generation.current
    locked.current = true; setBusy(true)
    await readActual(owner)
    if (generation.current === owner) { locked.current = false; setBusy(false) }
  }
  async function change(patch: Partial<DesktopPreferences>) {
    if (locked.current || !preferences || readFailed) return
    const owner = generation.current
    locked.current = true; setBusy(true); setChangeFailed(false)
    try {
      const actual = await setDesktopPreferences(patch)
      if (generation.current === owner) { setPreferences(actual); setReadFailed(false) }
    } catch {
      if (generation.current === owner) { setChangeFailed(true); await readActual(owner) }
    } finally { if (generation.current === owner) { locked.current = false; setBusy(false) } }
  }
  const disabled = busy || readFailed || !preferences
  return <section aria-label={t('desktopPreferences')} className="space-y-4 rounded-lg border border-border p-4">
    <h2 className="font-medium">{t('thisMachine')}</h2>
    {busy && (preferences === null
      ? <SkeletonContent label={t('loadingDesktop')} layout="form" />
      : <p role="status">{t('updatingDesktop')}</p>)}
    <div hidden={preferences === null} className="space-y-4">
    <label className="flex items-center justify-between gap-3 text-sm">{t('startWithWindows')}
      <input type="checkbox" role="switch" aria-label={t('startWithWindows')} disabled={disabled} checked={preferences?.launchAtLogin ?? false} onChange={event => { void change({ launchAtLogin: event.target.checked }) }} />
    </label>
    <label className="flex items-center justify-between gap-3 text-sm">{t('closeToTray')}
      <input type="checkbox" role="switch" aria-label={t('closeToTray')} disabled={disabled} checked={preferences?.closeToTray ?? false} onChange={event => { void change({ closeToTray: event.target.checked }) }} />
    </label>
    </div>
    {changeFailed && <p role="alert">{t('changeFailed')}</p>}
    {readFailed && <div className="space-y-3"><p role="alert">{t('loadFailed')}</p><Button type="button" variant="outline" disabled={busy} onClick={() => { void retry() }}>{t('retryDesktop')}</Button></div>}
  </section>
}
