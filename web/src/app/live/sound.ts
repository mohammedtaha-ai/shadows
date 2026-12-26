// One job: a call's sound: the microphone as pieces to send, and the voice's pieces played in
// order until the person speaks over them.
import { microphoneError } from '@/app/voice'
import capture from './capture.worklet.js?url&no-inline'

const VOICE_RATE = 24_000

/** Loudness of what an analyser hears now, 0 to 1. */
function loudness(analyser: AnalyserNode, samples: Float32Array<ArrayBuffer>): number {
  analyser.getFloatTimeDomainData(samples)
  let sum = 0
  for (const sample of samples) sum += sample * sample
  return Math.min(1, Math.sqrt(sum / samples.length))
}

async function microphone(): Promise<MediaStream> {
  return navigator.mediaDevices.getUserMedia({
    audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true, autoGainControl: true },
  }).catch((error: unknown) => { throw microphoneError(error, 'call again') })
}

export class Sound {
  private stream: MediaStream
  private source!: MediaStreamAudioSourceNode
  private readonly context: AudioContext
  private readonly ear: AnalyserNode
  private readonly mouth: AnalyserNode
  private readonly worklet: AudioWorkletNode
  private readonly samples: Float32Array<ArrayBuffer>
  private readonly playing = new Set<AudioBufferSourceNode>()
  private readonly onLost: () => void
  private off = false
  private closed = false
  /** When the last piece queued so far ends, on the context's clock. */
  private until = 0

  private constructor(stream: MediaStream, context: AudioContext, onPiece: (pcm: string) => void, onTick: () => void, onLost: () => void) {
    this.stream = stream
    this.context = context
    this.onLost = onLost
    this.ear = context.createAnalyser()
    this.mouth = context.createAnalyser()
    this.ear.fftSize = this.mouth.fftSize = 1024
    this.samples = new Float32Array(1024)
    this.mouth.connect(context.destination)
    this.worklet = new AudioWorkletNode(context, 'capture', { numberOfOutputs: 0 })
    this.worklet.port.onmessage = (event: MessageEvent<ArrayBuffer>) => {
      if (!this.muted) onPiece(toBase64(event.data))
      onTick()
    }
    this.listen(stream)
  }

  private listen(stream: MediaStream) {
    this.stream = stream
    this.source = this.context.createMediaStreamSource(stream)
    this.source.connect(this.ear)
    this.source.connect(this.worklet)
    for (const track of stream.getAudioTracks()) {
      track.enabled = !this.off
      track.addEventListener('ended', () => void this.reopen(), { once: true })
    }
  }

  /** The microphone went away, a headset taken off perhaps: the one there is now takes over. */
  private async reopen() {
    if (this.closed) return
    this.source.disconnect()
    for (const track of this.stream.getTracks()) track.stop()
    try {
      const stream = await microphone()
      if (this.closed) for (const track of stream.getTracks()) track.stop()
      else this.listen(stream)
    } catch {
      if (!this.closed) this.onLost()
    }
  }

  /** `onTick` comes ten times a second as long as the sound runs, also in a hidden window,
   * where the browser slows every timer. `onLost` says no microphone is left. */
  static async open(onPiece: (pcm: string) => void, onTick: () => void, onLost: () => void): Promise<Sound> {
    if (!navigator.mediaDevices?.getUserMedia || typeof AudioWorkletNode === 'undefined') {
      throw new Error('This window cannot use the microphone. Open Shadows on this machine or over https.')
    }
    // Made before anything is awaited, while the person's press still allows sound.
    const context = new AudioContext()
    let stream: MediaStream | null = null
    try {
      stream = await microphone()
      await context.audioWorklet.addModule(capture)
      await context.resume()
      return new Sound(stream, context, onPiece, onTick, onLost)
    } catch (error) {
      for (const track of stream?.getTracks() ?? []) track.stop()
      void context.close()
      throw error
    }
  }

  get muted(): boolean { return this.off }
  set muted(muted: boolean) {
    this.off = muted
    for (const track of this.stream.getAudioTracks()) track.enabled = !muted
  }

  get speaking(): boolean { return this.playing.size > 0 }

  /** Loudness now of whoever is speaking. */
  level(): number { return loudness(this.speaking ? this.mouth : this.ear, this.samples) }

  play(pcm: string) {
    const bytes = Uint8Array.from(atob(pcm), char => char.charCodeAt(0))
    const said = new Int16Array(bytes.buffer, 0, bytes.length >> 1)
    if (said.length === 0) return
    const buffer = this.context.createBuffer(1, said.length, VOICE_RATE)
    const channel = buffer.getChannelData(0)
    said.forEach((sample, at) => { channel[at] = sample / 32768 })
    const source = this.context.createBufferSource()
    source.buffer = buffer
    source.connect(this.mouth)
    source.onended = () => this.playing.delete(source)
    // A little ahead after a silence, so a late piece leaves no gap.
    const at = Math.max(this.context.currentTime + 0.08, this.until)
    source.start(at)
    this.until = at + buffer.duration
    this.playing.add(source)
  }

  /** Stops what is being said and forgets what was to come. */
  hush() {
    for (const source of this.playing) { source.onended = null; source.stop() }
    this.playing.clear()
    this.until = 0
  }

  close() {
    this.closed = true
    this.hush()
    for (const track of this.stream.getTracks()) track.stop()
    void this.context.close()
  }
}

function toBase64(buffer: ArrayBuffer): string {
  let text = ''
  for (const byte of new Uint8Array(buffer)) text += String.fromCharCode(byte)
  return btoa(text)
}
