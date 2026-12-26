// One job: the call as the person sees it: who is speaking, the latest words, mute and hang up.
import { Link, useParams } from '@tanstack/react-router'
import { Mic, MicOff, PhoneOff, X } from 'lucide-react'
import { useQuery } from '@tanstack/react-query'
import { useEffect } from 'react'
import { agentsQuery } from '@/api/aylul-profiles'
import { useOpenSettings } from '@/app/navigation'
import { Button } from '@/components/ui/button'
import { cn } from 'cn'
import { endCall, toggleMute, useLiveCall, type LiveCall } from './call'
import { Character } from './character'
import { useCompanionCall } from './companion'

function says(call: LiveCall): string {
  if (call.phase === 'calling') return 'Calling…'
  if (call.phase === 'ended') return 'The call ended'
  if (call.reconnecting) return 'Reconnecting…'
  if (call.working) return `${name(call)} is working. You can keep talking.`
  return call.muted ? 'Your microphone is off' : 'Listening. Just speak.'
}

const name = (call: LiveCall) => call.agent === null ? 'The agent' : call.agent.charAt(0).toUpperCase() + call.agent.slice(1)

/** She wears what the person chose for this agent. */
function useLook(profile: string | null) {
  const agent = useQuery({ ...agentsQuery, enabled: profile !== null }).data?.agents.find(one => one.slug === profile)
  return { color: agent?.character_color, outfit: agent?.outfit }
}

function Call({ call, floating }: { call: LiveCall; floating: boolean }) {
  const openSettings = useOpenSettings()
  const look = useLook(call.profile)
  const lines = call.said.slice(floating ? -1 : -2)
  const controls = (
    <span className="flex shrink-0 items-center gap-1.5">
      {call.phase === 'talking' && <Button type="button" size="icon-sm" variant={call.muted ? 'secondary' : 'ghost'}
        aria-label={call.muted ? 'Turn the microphone on' : 'Mute'} title={call.muted ? 'Turn the microphone on' : 'Mute'} aria-pressed={call.muted} onClick={toggleMute}>
        {call.muted ? <MicOff aria-hidden /> : <Mic aria-hidden />}
      </Button>}
      {call.phase === 'ended'
        ? <Button type="button" size="icon-sm" variant="ghost" aria-label="Dismiss" title="Dismiss" onClick={endCall}><X aria-hidden /></Button>
        : <Button type="button" size="icon-sm" variant="destructive" aria-label="End the call" title="End the call" onClick={endCall}><PhoneOff aria-hidden /></Button>}
    </span>
  )
  const who = (
    <span className="min-w-0 flex-1">
      <span dir="auto" className="block truncate font-semibold">{name(call)}</span>
      <span role="status" className="block text-xs text-muted-foreground">{says(call)}</span>
    </span>
  )
  const words = <>
    {call.problem !== null && (
      <p role="alert" className="text-destructive-foreground">
        {call.problem}{' '}
        <button type="button" className="underline underline-offset-2" onClick={() => openSettings('voice')}>Voice settings</button>
      </p>
    )}
    {lines.map(said => (
      <p key={said.id} dir="auto" className={cn('line-clamp-4 text-pretty', said.by === 'person' ? 'text-muted-foreground' : 'text-foreground')}>{said.text}</p>
    ))}
  </>
  if (floating) return (
    <section aria-label="Live call" className="fixed end-4 bottom-4 z-40 w-72 max-w-[calc(100vw-2rem)] rounded-2xl border border-accent-line/45 bg-card p-4 text-sm shadow-xl">
      <div className="flex justify-center"><Character call={call} {...look} size={176} /></div>
      <div className="flex items-center gap-3">{who}{controls}</div>
      <div className="mt-2 space-y-1.5">{words}</div>
      {call.projectId !== null && (
        <Link to="/projects/$projectId/threads/$threadId" params={{ projectId: call.projectId, threadId: call.threadId }}
          className="mt-3 inline-block text-xs text-muted-foreground underline-offset-2 hover:text-foreground hover:underline">Open the conversation</Link>
      )}
    </section>
  )
  return (
    <section aria-label="Live call" className="flex items-center gap-3 rounded-2xl border border-accent-line/45 bg-accent/15 py-2 pe-4 ps-2 text-sm">
      <Character call={call} {...look} size={112} />
      <div className="min-w-0 flex-1 space-y-1.5">
        <div className="flex items-start gap-3">{who}{controls}</div>
        {words}
      </div>
    </section>
  )
}

/** The call inside its own conversation. */
export function CallStrip({ threadId }: { threadId: string }) {
  const call = useLiveCall()
  return call?.threadId === threadId ? <Call call={call} floating={false} /> : null
}

let docks = 0

/** The shell holds the call's controls: when it goes away, so does the call, or the microphone
 * would stay open with nothing to close it. A dock that mounts again at once keeps it. */
function useEndWithShell() {
  useEffect(() => {
    docks += 1
    return () => {
      docks -= 1
      queueMicrotask(() => { if (docks === 0) endCall() })
    }
  }, [])
}

/** The call over every other page. */
export function CallDock() {
  useEndWithShell()
  useCompanionCall()
  const call = useLiveCall()
  const { threadId } = useParams({ strict: false })
  return call === null || call.threadId === threadId ? null : <Call call={call} floating />
}
