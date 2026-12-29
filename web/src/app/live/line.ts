import { tr } from '@/i18n'
// One job: the socket of a call: what goes to the voice, what comes back, and joining the same
// call again when the provider moves it or the network drops.

export interface LineEvents {
  /** The call can be spoken into. */
  ready: () => void
  /** The connection dropped and the same call is being joined again. */
  lost: () => void
  audio: (pcm: string) => void
  /** The person spoke over the voice: nothing queued may still be heard. */
  interrupted: () => void
  /** Words as they are understood; `id` groups the parts of one utterance. */
  words: (id: string, by: 'person' | 'voice', text: string) => void
  /** The utterance `id` is complete. */
  said: (id: string) => void
  /** The voice asks the client to do something; answer it with `answer`. */
  asks: (callId: string, tool: string, input: Record<string, unknown>) => void
  /** The limit of the call's key cut it off, with the provider's `error`: it goes on only as a
   * new call. */
  limit: (error: object) => void
  /** The call is over. `problem` says why when nobody ended it. */
  ended: (problem: string | null) => void
}

interface Frame {
  event_type?: string
  data?: string
  transcript_id?: string
  source?: string
  transcription_type?: string
  text?: string
  call_id?: string
  name?: string
  arguments?: Record<string, unknown>
  error?: { code?: string | number; message?: string }
}

/** The waits before the call is joined again; after the last it is given up. */
const WAITS = [300, 1_000, 2_000, 4_000, 8_000, 15_000]
/** A connection counts as good again only after this long, so one that is accepted and closed
 * at once is not joined for ever. */
const STABLE_MS = 10_000
const LIMITS = new Set(['rate_limit_exceeded', 'quota_exceeded', 'too_many_requests', 'resource_exhausted', '429'])
/** Frames that do not show that the call goes on. */
const CLOSING = new Set(['error', 'interaction.completed', 'interaction.cancelled'])
/** The limits in the words a socket is closed with. */
const LIMIT_WORDS = /quota|rate limit|resource.exhausted/i

export class Line {
  private readonly address: string
  private readonly id: string
  private readonly on: LineEvents
  private socket: WebSocket | null = null
  private open = false
  private over = false
  private tries = 0
  private problem: string | null = null
  private limit: object | null = null
  private retry: ReturnType<typeof setTimeout> | undefined
  private stable: ReturnType<typeof setTimeout> | undefined
  /** Answers and news written while the call was being joined again. */
  private waiting: string[] = []
  private readonly speakers = new Map<string, 'person' | 'voice'>()

  constructor(call: { id: string; socket: string }, on: LineEvents) {
    this.id = call.id
    this.address = call.socket
    this.on = on
    window.addEventListener('online', this.atOnce)
    this.join()
  }

  /** The network is back, so a join that waits need not. */
  private readonly atOnce = () => {
    if (this.retry === undefined) return
    clearTimeout(this.retry)
    this.join()
  }

  private join() {
    this.retry = undefined
    const socket = new WebSocket(this.address)
    // Frames are read as they arrive: waiting on a Blob could put the sound out of order.
    socket.binaryType = 'arraybuffer'
    this.socket = socket
    socket.onopen = () => socket.send(JSON.stringify({ event_type: 'interaction.connect', id: this.id }))
    socket.onmessage = (event: MessageEvent<string | ArrayBuffer>) => {
      const text = typeof event.data === 'string' ? event.data : new TextDecoder().decode(event.data)
      if (socket === this.socket && !this.over) this.read(JSON.parse(text) as Frame)
    }
    socket.onclose = ({ reason }) => {
      if (socket !== this.socket || this.over) return
      this.open = false
      clearTimeout(this.stable)
      if (LIMIT_WORDS.test(reason)) this.limit ??= { message: reason }
      if (this.limit !== null) return this.finish(null)
      if (this.problem !== null || this.tries >= WAITS.length) {
        return this.finish(this.problem ?? tr('live.cutOff'))
      }
      this.retry = setTimeout(() => this.join(), WAITS[this.tries])
      this.tries += 1
      this.on.lost()
    }
  }

  private read(frame: Frame) {
    // An error the call went on after is not why a later call ends.
    if (!CLOSING.has(frame.event_type ?? '')) this.problem = this.limit = null
    switch (frame.event_type) {
      case 'interaction.connected':
        this.open = true
        this.stable = setTimeout(() => { this.tries = 0 }, STABLE_MS)
        for (const text of this.waiting.splice(0)) this.socket?.send(text)
        return this.on.ready()
      case 'output.audio.append':
        return this.on.audio(frame.data ?? '')
      case 'output.interrupted':
        return this.on.interrupted()
      case 'output.transcript.start':
        this.speakers.set(frame.transcript_id ?? '', frame.source === 'user' ? 'person' : 'voice')
        return
      case 'output.transcript.delta': {
        const id = frame.transcript_id ?? ''
        if (frame.transcription_type === 'interim' || !frame.text) return
        return this.on.words(id, this.speakers.get(id) ?? 'voice', frame.text)
      }
      case 'output.transcript.stop':
        this.speakers.delete(frame.transcript_id ?? '')
        return this.on.said(frame.transcript_id ?? '')
      case 'function_call':
        return this.on.asks(frame.call_id ?? '', frame.name ?? '', frame.arguments ?? {})
      case 'interaction.completed':
      case 'interaction.cancelled':
        return this.finish(this.problem)
      case 'error':
        // The provider moves the call: the socket closes next and the call is joined again.
        if (frame.error?.code === 'requires_reconnection') {
          this.problem = this.limit = null
          return
        }
        if (LIMITS.has(String(frame.error?.code).toLowerCase())) this.limit = frame.error!
        else this.problem = tr('live.endedBy', { reason: frame.error?.message ?? tr('live.noReason') })
        return
      default:
    }
  }

  private send(frame: object, keep: boolean) {
    const text = JSON.stringify(frame)
    if (this.open && this.socket?.readyState === WebSocket.OPEN) this.socket.send(text)
    else if (keep && !this.over) this.waiting.push(text)
  }

  /** A piece of the microphone; one that cannot go now is dropped, for it would come too late. */
  hear(pcm: string) { this.send({ event_type: 'input.audio.append', data: pcm }, false) }

  /** The microphone was muted, so what was said is complete. */
  pause() { this.send({ event_type: 'input.audio.stop' }, false) }

  answer(callId: string, tool: string, result: object) {
    this.send({ event_type: 'function_result', call_id: callId, name: tool, is_error: false, result }, true)
  }

  /** News from the app, for the voice to tell. */
  tell(news: string) {
    this.send({ event_type: 'input', content: [{ type: 'text', text: `[Shadows] ${news}` }] }, true)
  }

  hangUp() {
    this.limit = null
    this.send({ event_type: 'interaction.complete' }, false)
    this.finish(null)
  }

  private finish(problem: string | null) {
    if (this.over) return
    this.over = true
    clearTimeout(this.retry)
    clearTimeout(this.stable)
    window.removeEventListener('online', this.atOnce)
    this.socket?.close()
    if (this.limit !== null) this.on.limit(this.limit)
    else this.on.ended(problem)
  }
}
