// One job: reading each reply aloud as it lands, for a person who asked for that.

import { useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef } from 'react'
import { type ThreadEntry, wasCut } from '@/api/threads'
import { say, sentences, spoken, stopSpeaking, useVoiceChoices } from '@/app/voice'

/** A message as it is heard: nobody sees the mark of one that was cut, so `cut` says it. */
const heard = (entry: ThreadEntry, cut: string): string => wasCut(entry) ? `${entry.body}\n\n${cut}` : entry.body

/** All that the turn `op` said, as the conversation keeps it. */
export function landedReply(entries: readonly ThreadEntry[] | undefined, op: string | null, cut: string): { op: string; text: string } | null {
  if (op === null) return null
  const said = (entries ?? []).filter(entry => entry.kind === 'AgentMessage' && entry.operation_id === op)
  return said.length === 0 ? null : { op, text: said.map(entry => heard(entry, cut)).join('\n\n') }
}

/** Reads each reply that lands while the conversation is open, once its turn has ended. It is read as
 * by the message's own button, which stops it and says why it was not heard, but by this device alone:
 * a reply goes to a provider only for a press that asks for it. */
export function useSpokenReplies(entries: readonly ThreadEntry[] | undefined, running: boolean, cut: string, talking = false): void {
  const client = useQueryClient()
  const { readReplies: on } = useVoiceChoices()
  const read = useRef<number | null>(null)
  const reading = useRef<string | null>(null)
  const latest = entries?.findLast(entry => entry.kind === 'AgentMessage')
  const [id, ordinal, body] = [latest?.id ?? '', latest?.ordinal ?? -1, latest ? heard(latest, cut) : '']
  const loaded = entries !== undefined
  useEffect(() => {
    if (!loaded) return
    // What was here when the conversation opened has been read by eye.
    if (read.current === null) {
      read.current = ordinal
      return
    }
    if (running || ordinal <= read.current) return
    read.current = ordinal
    // Talk already reads this turn sentence by sentence. Do not replay it when Talk ends.
    if (!on || talking) return
    reading.current = id
    say(client, id, sentences(spoken(body), 0, true).parts, 'device')
  }, [client, loaded, running, id, ordinal, body, on, talking])
  useEffect(() => () => { if (reading.current !== null) stopSpeaking(reading.current) }, [])
}
