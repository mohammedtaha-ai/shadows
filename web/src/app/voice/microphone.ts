// One job: the open microphone: its loudness and the recordings taken from it.
import { VoiceError } from './voice-error'
import { toWav } from './wav'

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
      throw new VoiceError('cannotRecord')
    }
    try {
      return new Microphone(await navigator.mediaDevices.getUserMedia({
        audio: { echoCancellation: true, noiseSuppression: true },
      }))
    } catch (error) {
      const name = error instanceof DOMException ? error.name : ''
      throw new VoiceError(name === 'NotFoundError' ? 'noMicrophone' : 'microphoneBlocked', { cause: error })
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
    if (!wav || recording.size === 0) return recording
    return toWav(recording).catch((cause: unknown) => { throw new VoiceError('notWrittenDown', { cause }) })
  }

  private stop(): Promise<Blob> {
    const recorder = this.recorder
    this.recorder = null
    if (recorder === null || recorder.state === 'inactive') return Promise.resolve(new Blob())
    return new Promise(resolve => {
      recorder.onstop = () => {
        const recording = new Blob(this.chunks, { type: recorder.mimeType || 'audio/webm' })
        // The caller alone holds the sound from here, so it goes when they are done with it.
        this.chunks = []
        resolve(recording)
      }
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
