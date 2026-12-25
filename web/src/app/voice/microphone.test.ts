// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from 'vitest'
import { Microphone } from './microphone'

afterEach(() => vi.unstubAllGlobals())

it.each([
  ['NotAllowedError', 'microphoneBlocked'],
  ['NotFoundError', 'noMicrophone'],
  ['NotReadableError', 'microphoneBusy'],
])('a browser that answers %s is told to the person as %s', async (name, code) => {
  vi.stubGlobal('MediaRecorder', class {})
  vi.stubGlobal('navigator', { mediaDevices: { getUserMedia: () => Promise.reject(new DOMException('', name)) } })
  await expect(Microphone.open()).rejects.toMatchObject({ code })
})
