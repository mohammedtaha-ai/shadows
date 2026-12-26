// One job: the open microphone: its loudness and the recordings taken from it.
import { isDesktop } from '@/desktop'
import { toWav } from './wav'

/** Why the microphone did not open, in words that say what to do. `again` is what the person
 * does next. */
export function microphoneError(error: unknown, again: string): Error {
  const name = error instanceof DOMException ? error.name : ''
  const windowsApp = isDesktop() && navigator.userAgent.includes('Windows')
  return new Error(name === 'NotFoundError' ? 'No microphone was found.'
    : name === 'NotReadableError' ? 'Another program is using the microphone.'
    : name === 'NotAllowedError' && windowsApp
      ? `The microphone is blocked. In Windows, open Settings > Privacy & security > Microphone, turn on “Let desktop apps access your microphone”, then ${again}.`
      : `The microphone is blocked. Allow it for this page, then ${again}.`, { cause: error })
}

export class Microphone {
  private readonly stream: MediaStream
  private readonly context: AudioContext
  private readonly analyser: AnalyserNode
  private readonly samples: Float32Array<ArrayBuffer>
  private recorder: MediaRecorder | null = null
  private chunks: Blob[] = []

  private constructor(stream: MediaStream) {
    this.stream = stream
    this.context = new AudioContext()
    this.analyser = this.context.createAnalyser()
    this.analyser.fftSize = 1024
    this.samples = new Float32Array(this.analyser.fftSize)
    this.context.createMediaStreamSource(stream).connect(this.analyser)
  }

  static async open(): Promise<Microphone> {
    if (!navigator.mediaDevices?.getUserMedia || typeof MediaRecorder === 'undefined') {
      throw new Error('This window cannot record. Open Shadows on this machine or over https.')
    }
    try {
      return new Microphone(await navigator.mediaDevices.getUserMedia({
        audio: { echoCancellation: true, noiseSuppression: true },
      }))
    } catch (error) {
      throw microphoneError(error, 'press again')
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
    this.chunks = []
    const recorder = new MediaRecorder(this.stream)
    recorder.ondataavailable = event => { if (event.data.size > 0) this.chunks.push(event.data) }
    recorder.start()
    this.recorder = recorder
  }

  /** The recording, in the browser's own format, or as WAV for a provider that takes no other. */
  async finish(wav = false): Promise<Blob> {
    const recording = await this.stop()
    return wav && recording.size > 0 ? toWav(recording) : recording
  }

  private stop(): Promise<Blob> {
    const recorder = this.recorder
    this.recorder = null
    if (recorder === null || recorder.state === 'inactive') return Promise.resolve(new Blob())
    return new Promise(resolve => {
      recorder.onstop = () => resolve(new Blob(this.chunks, { type: recorder.mimeType || 'audio/webm' }))
      recorder.stop()
    })
  }

  discard() {
    if (this.recorder !== null && this.recorder.state !== 'inactive') {
      this.recorder.ondataavailable = null
      this.recorder.stop()
    }
    this.recorder = null
  }

  close() {
    this.discard()
    for (const track of this.stream.getTracks()) track.stop()
    void this.context.close()
  }
}
