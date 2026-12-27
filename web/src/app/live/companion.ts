// One job: the character on the desktop as a side of the call: it shows this window's call and
// can start, mute and end it, also while this window is hidden.
import { tr } from '@/i18n'
import { useEffect } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import { agentsQuery, agentThreadsQuery } from '@/api/aylul-profiles'
import { createThread } from '@/api/threads'
import { companionBinding, isDesktop, onLiveRequest, shareLiveCall, showMain, targetCompanionThread, type LiveCallView } from '@/desktop'
import type { QueryClient } from '@tanstack/react-query'
import { currentCall, endCall, heardNow, onCall, onPulse, refuseCall, startCall, toggleMute } from './call'

/** The bubble holds two lines: the end of what is being said. */
const WORDS = 110
/** Her last words stay a moment after she said them. */
const READ_MS = 3_000
let spoke = 0

function view(): LiveCallView | null {
  const call = currentCall()
  if (call === null) return null
  const { loudness, voice } = heardNow()
  if (voice) spoke = performance.now()
  const last = call.said.at(-1)
  const words = last?.by === 'voice' && performance.now() - spoke < READ_MS ? last.text.trim() : ''
  // Her window has no word for a dropped connection; calling is what is happening.
  const phase = call.reconnecting && call.phase === 'talking' ? 'calling' : call.phase
  return {
    phase, agent: call.agent, muted: call.muted, working: call.working, loudness,
    speaker: phase !== 'talking' ? null : voice ? 'voice' : 'person',
    words: words === '' ? null : words.length <= WORDS ? words : `…${words.slice(-WORDS).replace(/^\S*\s/, '')}`,
    problem: call.problem?.slice(0, 240) ?? null,
  }
}

/** The conversation the character is in, or a new one with its agent. */
async function conversation(client: QueryClient): Promise<string> {
  const { agent, target, generation } = await companionBinding()
  if (agent === null) throw new Error(tr('live.chooseAgentFirst'))
  if (target !== null) return target.threadId
  const { project_id } = await client.fetchQuery(agentsQuery)
  const thread = await createThread(project_id, { command_id: crypto.randomUUID(), title: 'New conversation', harness: 'aylul', profile: agent })
  void client.invalidateQueries({ queryKey: agentThreadsQuery(agent).queryKey })
  // She shows the conversation when she can; the call does not depend on it.
  await targetCompanionThread(thread.id, generation).catch(() => {})
  return thread.id
}

/** Some webviews open the microphone only for a window that is seen. */
const UNSEEN_MS = 2_500

async function begin(client: QueryClient) {
  let unseen: ReturnType<typeof setTimeout> | undefined
  try {
    const thread = await conversation(client)
    unseen = setTimeout(() => {
      if (document.visibilityState === 'hidden' && currentCall()?.phase === 'calling') void showMain().catch(() => {})
    }, UNSEEN_MS)
    await startCall(thread, () => clearTimeout(unseen))
  } catch (error) {
    // Native code answers a failure with a plain string.
    refuseCall(error instanceof Error ? error.message : typeof error === 'string' ? error : tr('live.notOpened'))
  } finally {
    clearTimeout(unseen)
  }
}

export function useCompanionCall() {
  const client = useQueryClient()
  useEffect(() => {
    if (!isDesktop()) return
    let busy = false
    let shown = false
    const share = () => {
      const now = view()
      // The end is always told; of the rest, the next one makes up for one that is late.
      if ((busy && now !== null && now.phase !== 'ended') || (now === null && !shown)) return
      busy = true
      shown = now !== null
      void shareLiveCall(now).catch(() => {}).finally(() => { busy = false })
    }
    const offs = [onCall(share), onPulse(share), onLiveRequest(request => {
      if (request === 'start') void begin(client)
      else if (request === 'mute') toggleMute()
      else endCall()
    })]
    return () => { for (const off of offs) off() }
  }, [client])
}
