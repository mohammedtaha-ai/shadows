// One job: the call as the person sees it: who is speaking, the latest words, mute and hang up.
import { Link, useParams } from '@tanstack/react-router'
import { Mic, MicOff, PhoneOff, X } from 'lucide-react'
import { useEffect, useRef } from 'react'
import { useOpenSettings } from '@/app/navigation'
import { Button } from '@/components/ui/button'
import { cn } from 'cn'
import { endCall, heardNow, toggleMute, useLiveCall, type LiveCall } from './call'

function says(call: LiveCall): string {
  if (call.phase === 'calling') return 'Calling…'
  if (call.phase === 'ended') return 'The call ended'
  if (call.working) return `${name(call)} is working. You can keep talking.`
  return call.muted ? 'Your microphone is off' : 'Listening. Just speak.'
}

const name = (call: LiveCall) => call.agent === null ? 'The agent' : call.agent.charAt(0).toUpperCase() + call.agent.slice(1)

/** Swells with the voice of whoever speaks. */
function Orb({ call }: { call: LiveCall }) {
  const orb = useRef<HTMLSpanElement>(null)
  const live = call.phase === 'talking'
  useEffect(() => {
    if (!live) return
    let frame = 0
    let size = 0
    const draw = () => {
      const { level, voice } = heardNow()
      // Speech sits low on a linear scale; the root lifts it into view.
      size += (Math.min(1, Math.sqrt(level) * 1.8) - size) * 0.25
      orb.current?.style.setProperty('--loud', size.toFixed(3))
      orb.current?.toggleAttribute('data-voice', voice)
      frame = requestAnimationFrame(draw)
    }
    draw()
    return () => cancelAnimationFrame(frame)
  }, [live])
  return (
    <span ref={orb} aria-hidden className={cn('live-orb', call.phase === 'calling' && 'animate-pulse motion-reduce:animate-none', call.phase === 'ended' && 'opacity-40')} />
  )
}

function Call({ call, floating }: { call: LiveCall; floating: boolean }) {
  const openSettings = useOpenSettings()
  const lines = call.said.slice(floating ? -2 : -3)
  return (
    <section aria-label="Live call" className={cn(
      'rounded-2xl border border-accent-line/45 bg-card text-sm',
      floating ? 'fixed end-4 bottom-4 z-40 w-80 max-w-[calc(100vw-2rem)] p-4 shadow-xl' : 'bg-accent/15 px-4 py-3',
    )}>
      <div className="flex items-center gap-3">
        <Orb call={call} />
        <span className="min-w-0 flex-1">
          <span dir="auto" className="block truncate font-semibold">{name(call)}</span>
          <span role="status" className="block text-xs text-muted-foreground">{says(call)}</span>
        </span>
        {call.phase === 'talking' && <Button type="button" size="icon-sm" variant={call.muted ? 'secondary' : 'ghost'}
          aria-label={call.muted ? 'Turn the microphone on' : 'Mute'} title={call.muted ? 'Turn the microphone on' : 'Mute'} aria-pressed={call.muted} onClick={toggleMute}>
          {call.muted ? <MicOff aria-hidden /> : <Mic aria-hidden />}
        </Button>}
        {call.phase === 'ended'
          ? <Button type="button" size="icon-sm" variant="ghost" aria-label="Dismiss" title="Dismiss" onClick={endCall}><X aria-hidden /></Button>
          : <Button type="button" size="icon-sm" variant="destructive" aria-label="End the call" title="End the call" onClick={endCall}><PhoneOff aria-hidden /></Button>}
      </div>
      {call.problem !== null && (
        <p role="alert" className="mt-2 text-destructive-foreground">
          {call.problem}{' '}
          <button type="button" className="underline underline-offset-2" onClick={() => openSettings('voice')}>Voice settings</button>
        </p>
      )}
      {lines.length > 0 && (
        <div aria-live="off" className="mt-3 space-y-1.5 border-t border-border pt-3">
          {lines.map(said => (
            <p key={said.id} dir="auto" className={cn('text-pretty', floating ? 'line-clamp-5' : 'line-clamp-4', said.by === 'person' ? 'text-muted-foreground' : 'text-foreground')}>{said.text}</p>
          ))}
        </div>
      )}
      {floating && call.projectId !== null && (
        <Link to="/projects/$projectId/threads/$threadId" params={{ projectId: call.projectId, threadId: call.threadId }}
          className="mt-3 inline-block text-xs text-muted-foreground underline-offset-2 hover:text-foreground hover:underline">Open the conversation</Link>
      )}
    </section>
  )
}

/** The call inside its own conversation. */
export function CallStrip({ threadId }: { threadId: string }) {
  const call = useLiveCall()
  return call?.threadId === threadId ? <Call call={call} floating={false} /> : null
}

/** The call over every other page. */
export function CallDock() {
  const call = useLiveCall()
  const { threadId } = useParams({ strict: false })
  return call === null || call.threadId === threadId ? null : <Call call={call} floating />
}
