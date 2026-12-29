// The microphone's sound as the provider takes it: 16 kHz, 16-bit, one channel, a tenth of a
// second at a time.
const RATE = 16000
const FRAME = 1600

class Capture extends AudioWorkletProcessor {
  constructor() {
    super()
    this.step = sampleRate / RATE
    this.frame = new Int16Array(FRAME)
    this.filled = 0
    // Samples waiting to be averaged into the next one, and how much of it they are.
    this.sum = 0
    this.weight = 0
  }

  process(inputs) {
    const samples = inputs[0][0]
    if (samples === undefined) return true
    for (const sample of samples) {
      let left = 1
      // Averaging the samples a new one covers keeps high sounds from folding into speech.
      while (this.weight + left >= this.step) {
        const part = this.step - this.weight
        this.write((this.sum + sample * part) / this.step)
        left -= part
        this.sum = 0
        this.weight = 0
      }
      this.sum += sample * left
      this.weight += left
    }
    return true
  }

  write(value) {
    this.frame[this.filled] = Math.max(-1, Math.min(1, value)) * 32767
    this.filled += 1
    if (this.filled < FRAME) return
    this.port.postMessage(this.frame.slice().buffer)
    this.filled = 0
  }
}

registerProcessor('capture', Capture)
