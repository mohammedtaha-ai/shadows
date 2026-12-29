import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { Sound } from './sound'

vi.mock('@/app/voice', () => ({ microphoneError: (error: Error) => error }))

class Track {
  enabled = true
  ended = () => {}
  stop() {}
  addEventListener(_type: string, listener: () => void) { this.ended = listener }
}
let tracks: Track[] = []
let unplugged = false
const connected: MediaStream[] = []

beforeEach(() => {
  tracks = []
  unplugged = false
  connected.length = 0
  const node = { connect() {}, disconnect() {}, fftSize: 0 }
  vi.stubGlobal('AudioContext', class {
    audioWorklet = { addModule: async () => {} }
    destination = node
    createAnalyser = () => node
    createMediaStreamSource = (stream: MediaStream) => { connected.push(stream); return node }
    resume = async () => {}
    close = async () => {}
  })
  vi.stubGlobal('AudioWorkletNode', class { port = {} })
  vi.stubGlobal('navigator', { mediaDevices: { getUserMedia: async () => {
    if (unplugged) throw new Error('none')
    const track = new Track()
    tracks.push(track)
    return { getTracks: () => [track], getAudioTracks: () => [track] }
  } } })
})
afterEach(() => vi.unstubAllGlobals())

it('goes over to another microphone, still muted, and says when none is left', async () => {
  const lost = vi.fn()
  const sound = await Sound.open(() => {}, () => {}, lost)
  sound.muted = true
  tracks[0].ended()
  await vi.waitFor(() => expect(connected).toHaveLength(2))
  expect(tracks[1].enabled).toBe(false)
  expect(lost).not.toHaveBeenCalled()
  unplugged = true
  tracks[1].ended()
  await vi.waitFor(() => expect(lost).toHaveBeenCalled())
  sound.close()
})
