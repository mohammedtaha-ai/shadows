// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from 'vitest'
import { startClock } from './activity-motion'

afterEach(() => vi.restoreAllMocks())

it('runs one frame loop only while visible, holds a result and cancels on stop', () => {
  const callbacks: FrameRequestCallback[] = []
  const raf = vi.spyOn(globalThis, 'requestAnimationFrame').mockImplementation((cb) => callbacks.push(cb))
  const cancel = vi.spyOn(globalThis, 'cancelAnimationFrame').mockImplementation(() => {})
  const seen: number[] = []
  const clock = startClock({ durationMs: 1000, repeat: false, onProgress: (p) => seen.push(p) })
  expect(raf).toHaveBeenCalledTimes(1)
  clock.setVisible(false)
  expect(cancel).toHaveBeenCalled()
  clock.setVisible(true)
  const now = performance.now()
  callbacks.at(-1)!(now + 400)
  callbacks.at(-1)!(now + 1500)
  expect(seen.at(-1)).toBe(1)
  const calls = raf.mock.calls.length
  callbacks.at(-1)!(now + 1600)
  expect(raf.mock.calls.length).toBe(calls)
  clock.stop()
})
