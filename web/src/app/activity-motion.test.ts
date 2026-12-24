// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from 'vitest'
import { startClock, durationMs, sampleActivity, isResult, type ActivityState } from './activity-motion'

const states: ActivityState[] = ['thinking', 'tool', 'writing', 'waiting', 'completed', 'error', 'idle']

afterEach(() => vi.restoreAllMocks())

it('samples seven states at the selected rate', () => {
  expect(states.map((s) => durationMs(s))).toEqual([3200, 4800, 7840, 5600, 4400, 4000, 0])
  expect(durationMs('tool', 1)).toBe(6000)
  for (const state of states) {
    for (const p of [0, 0.25, 0.5, 0.75, 1]) {
      const frame = sampleActivity(state, p, true)
      expect(frame.pieces).toHaveLength(4)
      for (const piece of frame.pieces) {
        expect(piece).toHaveLength(16)
        expect(piece.every(Number.isFinite)).toBe(true)
      }
      expect([frame.x, frame.y, frame.rotation, frame.scale].every(Number.isFinite)).toBe(true)
    }
  }
  for (const state of states.filter((s) => !isResult(s))) {
    const start = sampleActivity(state, 0, false)
    const end = sampleActivity(state, 1, false)
    expect(end.pieces).toEqual(start.pieces)
    expect(end.separation).toBeCloseTo(0)
  }
  const done = sampleActivity('completed', 1, false)
  expect(done.phase).toBeCloseTo(1)
  expect(sampleActivity('completed', 1, true).phase).toBeCloseTo(0)
  expect(sampleActivity('error', 1, false).phase).toBeCloseTo(1)
})

it('puts the pen tip on the ink while writing and keeps the pen in view', () => {
  const mid = sampleActivity('writing', 0.5, false)
  expect(mid.pen).toBeCloseTo(1)
  expect(mid.strokeOpacity).toBeCloseTo(1)
  expect(mid.stroke).toBeGreaterThan(0.2)
  expect(sampleActivity('writing', 0.5, false, true).strokeOpacity).toBe(0)
})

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
