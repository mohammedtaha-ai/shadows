// One job: what every way of writing speech down answers to, wherever it is done.
import type { VoiceError } from './voice-error'

/** Speech being taken down, from the press to its last word. */
export interface Take {
  /** Loudness now, 0 to 1. */
  level(): number
  /** Ends it. Answers the words `onWords` was not given. */
  finish(signal: AbortSignal): Promise<string>
  /** Lets the microphone go, and what is not written down with it. */
  close(): void
}

export interface TakeEvents {
  /** Words written down while the person still speaks. */
  onWords(words: string): void
  /** It stopped hearing by itself. What it heard until then is still to be asked for. */
  onStopped(problem: VoiceError): void
}

/** Who writes the person's words down. */
export interface Source {
  /** Names it among the places the person agreed to. */
  readonly key: string
  /** Whom outside this device the voice goes to, by name; `null` when it stays here. */
  readonly outside: string | null
  /** It holds the sound and writes it down at the end, so a failed `finish` can be asked again. Without it
   * the words come while the person speaks. */
  readonly keepsSound: boolean
  open(events: TakeEvents): Promise<Take>
}
