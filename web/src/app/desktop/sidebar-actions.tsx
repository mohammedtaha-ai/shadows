// One job: the desktop's own actions at the foot of the sidebar.
import { useState } from 'react'
import { Link } from '@tanstack/react-router'
import { capabilities, hideToTray } from '@/desktop'
import { useMessages } from '@/i18n'
import { desktopMessages } from './messages'

export function DesktopSidebarActions() {
  const [nativeError, setNativeError] = useState<string | null>(null)
  const t = useMessages(desktopMessages)
  return (
    <>
      {(capabilities.localCore || capabilities.tray) && <div className="flex gap-3 px-4 py-2 text-xs">
        {capabilities.localCore && <Link to="/aylul/activity">{t('localActivityLink')}</Link>}
        {capabilities.tray && <button onClick={() => { void hideToTray().catch(() => setNativeError(t('hideFailed'))) }}>{t('hideToTray')}</button>}
      </div>}
      {nativeError && <p role="alert" className="px-4 text-xs">{nativeError}</p>}
    </>
  )
}
