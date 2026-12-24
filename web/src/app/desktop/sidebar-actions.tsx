// One job: the desktop's own actions at the foot of the rail.
import { Activity, EyeOff } from 'lucide-react'
import { useState } from 'react'
import { Link } from '@tanstack/react-router'
import { capabilities, hideToTray } from '@/desktop'

export function DesktopRailActions({ className }: { className: string }) {
  const [nativeError, setNativeError] = useState<string | null>(null)
  return (
    <>
      {capabilities.localCore && <Link to="/aylul/activity" aria-label="Local activity" title="Local activity" className={className}><Activity aria-hidden className="size-[1.15rem]" /></Link>}
      {capabilities.tray && <button type="button" aria-label="Hide to tray" title="Hide to tray" className={className}
        onClick={() => { void hideToTray().catch(() => setNativeError('Unable to hide the window. Please retry.')) }}><EyeOff aria-hidden className="size-[1.15rem]" /></button>}
      {nativeError && <p role="alert" className="px-1 text-center text-[10px] text-destructive-foreground">{nativeError}</p>}
    </>
  )
}
