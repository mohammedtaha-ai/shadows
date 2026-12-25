// One job: the open microphone: its loudness and the recordings taken from it.
import { VoiceError } from './voice-error'
import { toWav } from './wav'

interface Recording {
  readonly recorder: MediaRecorder
  readonly chunks: Blob[]
  /** Also when the recorder stops by itself, as it does with its microphone. */
  readonly stopped: Promise<void>
}

export class Microphone {
  /** Told when the microphone goes away while it is open. What it recorded can still be finished. */
  onLost: () => void
  private readonly stream: MediaStream
  private readonly context: AudioContext
  private readonly analyser: AnalyserNode
  private readonly samples: Float32Array<ArrayBuffer>
  private recording: Recording | null = null
  private closed = false

  private constructor(stream: MediaStream, onLost: () => void) {
    this.stream = stream
    this.onLost = onLost
    // Our own `stop` never fires it: the device was unplugged, or its permission taken back.
    for (const track of stream.getTracks()) track.onended = () => this.onLost()
    this.context = new AudioContext()
    this.analyser = this.context.createAnalyser()
    this.analyser.fftSize = 1024
    this.samples = new Float32Array(this.analyser.fftSize)
    this.context.createMediaStreamSource(stream).connect(this.analyser)
  }

  static async open(onLost: () => void = () => {}): Promise<Microphone> {
    if (!navigator.mediaDevices?.getUserMedia || typeof MediaRecorder === 'undefined') {
      throw new VoiceError('cannotRecord')
    }
    try {
      return new Microphone(await navigator.mediaDevices.getUserMedia({
        audio: { echoCancellation: true, noiseSuppression: true },
      }), onLost)
    } catch (error) {
      const name = error instanceof DOMException ? error.name : ''
      throw new VoiceError(name === 'NotFoundError' ? 'noMicrophone'
        : name === 'NotReadableError' || name === 'AbortError' ? 'microphoneBusy' : 'microphoneBlocked', { cause: error })
    }
  }

  /** Loudness now, 0 to 1. */
  level(): number {
    this.analyser.getFloatTimeDomainData(this.samples)
    let sum = 0
    for (const sample of this.samples) sum += sample * sample
    return Math.min(1, Math.sqrt(sum / this.samples.length))
  }

  /** Starts a recording; one already running is thrown away. */
  record() {
    this.discard()
    const recorder = new MediaRecorder(this.stream)
    const chunks: Blob[] = []
    recorder.ondataavailable = event => { if (event.data.size > 0) chunks.push(event.data) }
    const stopped = new Promise<void>(resolve => { recorder.onstop = () => resolve() })
    recorder.start()
    this.recording = { recorder, chunks, stopped }
  }

  /** The recording, in the browser's own format, or as WAV for a provider that takes no other. */
  async finish(wav = false): Promise<Blob> {
    const recording = this.recording
    this.recording = null
    if (recording === null) return new Blob()
    const { recorder, chunks, stopped } = recording
    if (recorder.state !== 'inactive') recorder.stop()
    await stopped
    const sound = new Blob(chunks, { type: recorder.mimeType || 'audio/webm' })
    if (!wav || sound.size === 0) return sound
    return toWav(sound).catch((cause: unknown) => { throw new VoiceError('notWrittenDown', { cause }) })
  }

  discard() {
    if (this.recording !== null && this.recording.recorder.state !== 'inactive') {
      this.recording.recorder.ondataavailable = null
      this.recording.recorder.stop()
    }
    this.recording = null
  }

  close() {
    if (this.closed) return
    this.closed = true
    this.discard()
    for (const track of this.stream.getTracks()) track.stop()
    void this.context.close()
  }
}
