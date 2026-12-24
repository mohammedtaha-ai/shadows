// One job: a browser recording as WAV: 16 kHz, one channel, what speech models read.
const RATE = 16_000

export async function toWav(recording: Blob): Promise<Blob> {
  // Decoding resamples to the context's rate and mixes nothing: the channels are averaged here.
  const context = new OfflineAudioContext(1, 1, RATE)
  const sound = await context.decodeAudioData(await recording.arrayBuffer())
  const channels = Array.from({ length: sound.numberOfChannels }, (_, i) => sound.getChannelData(i))
  const view = new DataView(new ArrayBuffer(44 + sound.length * 2))
  const text = (at: number, value: string) => { for (let i = 0; i < value.length; i++) view.setUint8(at + i, value.charCodeAt(i)) }
  text(0, 'RIFF'); view.setUint32(4, 36 + sound.length * 2, true); text(8, 'WAVEfmt ')
  view.setUint32(16, 16, true); view.setUint16(20, 1, true); view.setUint16(22, 1, true)
  view.setUint32(24, RATE, true); view.setUint32(28, RATE * 2, true)
  view.setUint16(32, 2, true); view.setUint16(34, 16, true)
  text(36, 'data'); view.setUint32(40, sound.length * 2, true)
  for (let i = 0; i < sound.length; i++) {
    let sample = 0
    for (const channel of channels) sample += channel[i]! / channels.length
    view.setInt16(44 + i * 2, Math.max(-1, Math.min(1, sample)) * 0x7fff, true)
  }
  return new Blob([view.buffer], { type: 'audio/wav' })
}
