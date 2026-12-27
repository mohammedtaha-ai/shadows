// One job: the desktop's own actions at the foot of the rail.
import { tr } from '@/i18n'
import { Activity, EyeOff } from 'lucide-react'
import { useState } from 'react'
import { Link } from '@tanstack/react-router'
import { capabilities, hideToTray } from '@/desktop'

export function DesktopRailActions({ className }: { className: string }) {
  const [nativeError, setNativeError] = useState<string | null>(null)
  return (
    <>
      {capabilities.localCore && <Link to="/aylul/activity" aria-label={tr('desktop.localActivity')} title={tr('desktop.localActivity')} className={className}><Activity aria-hidden className="size-[1.15rem]" /></Link>}
      {capabilities.tray && <button type="button" aria-label={tr('desktop.hideToTray')} title={tr('desktop.hideToTray')} className={className}
        onClick={() => { void hideToTray().catch(() => setNativeError(tr('desktop.unableToHideTheWindowPleaseRetry'))) }}><EyeOff aria-hidden className="size-[1.15rem]" /></button>}
      {nativeError && <p role="alert" className="px-1 text-center text-[10px] text-destructive-foreground">{nativeError}</p>}
    </>
  )
}
