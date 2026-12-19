// One job: NYLRA's motion over time: its poses as pure functions of progress, played by the one clock that
// drives a visible live mark.

import { leaf, penTip, poses, strokePoint, type Piece } from './activity-geometry'

export type ActivityState = 'thinking' | 'tool' | 'writing' | 'waiting' | 'completed' | 'error' | 'idle'

/** Seconds each state takes at the reference rate (the motion study's timing). */
const REFERENCE_SECONDS: Record<ActivityState, number> = {
  thinking: 4, tool: 6, writing: 9.8, waiting: 7, completed: 5.5, error: 5, idle: 0,
}

/** The result states play once and hold; every other state returns to the leaf and repeats. */
export const isResult = (state: ActivityState): boolean => state === 'completed' || state === 'error'

export function durationMs(state: ActivityState, speed = 1.25): number {
  return Math.round((REFERENCE_SECONDS[state] / speed) * 1000)
}

export interface ActivityFrame {
  /** The four outlines, morphed between the leaf and the state's pose. */
  pieces: readonly Piece[]
  /** Each piece's own offset from the object, and its turn in degrees. */
  moves: readonly { x: number; y: number; turn: number }[]
  /** The whole object: translation in SVG units, rotation in degrees, scale. */
  x: number
  y: number
  rotation: number
  scale: number
  /** 0 intact, 1 fully fanned out; the orbit and dust follow it. */
  separation: number
  /** 0 at the leaf, 1 at the pose; drives the dust. */
  phase: number
  orbit: number
  orbitTurn: number
  /** Opacity of the pen's detail, and how much of the ink line is drawn. */
  pen: number
  stroke: number
  strokeOpacity: number
  /** Hue shift in degrees, so the result states leave the violet. */
  tint: number
}

const clamp = (x: number) => Math.min(1, Math.max(0, x))
const ease = (x: number) => 0.5 - 0.5 * Math.cos(Math.PI * clamp(x))
const mix = (a: number, b: number, h: number) => a + (b - a) * h
const ANGLES = [2.6, 3.98, 5.3, 0.55]
const TINT: Record<ActivityState, number> = {
  thinking: 0, tool: 0, writing: 0, completed: -118, waiting: 119, error: 70, idle: 0,
}

/**
 * The frame at `progress` (0 to 1) of the state's interval. A live result state holds
 * its result at the end; the preview plays the return to the leaf as well. `compact`
 * drops everything that needs room: the fan, the orbit and the writing translation.
 */
export function sampleActivity(state: ActivityState, progress: number, preview: boolean, compact = false): ActivityFrame {
  const D = REFERENCE_SECONDS[state]
  const t = clamp(progress) * D
  const returns = preview || !isResult(state)
  const target = state === 'thinking' || state === 'idle' ? leaf : poses[state]
  const enter = ease((t - 0.32) / 1.55)
  const leave = returns ? ease((t - D + 1.8) / 1.5) : 0
  const h = state === 'idle' ? 0 : state === 'thinking' ? ease((t - 0.35) / 3.2) : enter - leave
  const split = compact ? 0 : Math.sin(Math.PI * h)
  const writing = state === 'writing'
  const u = writing ? clamp((t - 2.4) / 4.7) : 0
  const inked = u * u * (3 - 2 * u)
  const scale = writing ? 1 - 0.4 * h : state === 'waiting' ? 1 + 0.045 * h * Math.sin(4 * t) : 1
  const follow = writing && !compact ? ease((t - 1.87) / 0.53) - ease((t - 7.3) / 0.6) : 0
  const [px, py] = strokePoint(inked)
  let x = (px - penTip[0] * scale) * follow
  const y = (py - penTip[1] * scale) * follow
  if (state === 'error' && !compact) x += Math.sin(t * 35) * 5 * clamp(1 - (t - 1.87) * 2) * enter ** 10
  const rotation = state === 'thinking' ? (compact ? 0 : 360 * h) : state === 'idle' || compact ? 0 : 360 * (enter + leave)
  return {
    pieces: leaf.map((from, i) => from.map((n, j) => mix(n, target[i]![j]!, h)) as unknown as Piece),
    moves: ANGLES.map((angle, i) => {
      const s = split * (24 + 5 * (i % 2)) + (state === 'tool' && !compact ? 4 * h ** 10 * Math.sin(6 * t - i) : 0)
      return { x: s * Math.cos(angle), y: s * Math.sin(angle), turn: (i % 2 ? 1 : -1) * split * 20 }
    }),
    x, y, rotation, scale, separation: split, phase: h,
    orbit: split, orbitTurn: h * 300,
    pen: writing ? h ** 5 : 0,
    stroke: inked,
    strokeOpacity: writing && !compact ? h : 0,
    tint: TINT[state] * h,
  }
}

/** The 24 specks of orbital light: where each is and how bright, for one frame. */
export function dustAt(i: number, frame: ActivityFrame): { x: number; y: number; opacity: number } {
  const r = 40 + ((i * 19) % 53) * frame.separation
  const angle = i * 2.4 + frame.phase * 4
  return {
    x: r * Math.cos(angle), y: r * Math.sin(angle) * 0.86,
    opacity: frame.separation * (0.5 + 0.5 * Math.sin(i + 14 * frame.phase)),
  }
}

export interface Clock {
  /** An off-screen mark waits; its elapsed time is kept. */
  setVisible(visible: boolean): void
  stop(): void
}

/**
 * One cancellable animation-frame loop. It runs only while the mark is on screen and the
 * tab is shown, repeats or holds at the end, and stops asking for frames once it holds.
 */
export function startClock(options: { durationMs: number; repeat: boolean; onProgress: (progress: number) => void }): Clock {
  let elapsed = 0
  let last = 0
  let frame = 0
  let visible = true
  let stopped = false
  const running = () => visible && !stopped && !document.hidden
  const tick = (now: number) => {
    frame = 0
    if (!running()) return
    elapsed += now - last
    last = now
    if (!options.repeat && elapsed >= options.durationMs) {
      options.onProgress(1)
      stopped = true
      return
    }
    options.onProgress((elapsed % options.durationMs) / options.durationMs)
    frame = requestAnimationFrame(tick)
  }
  const resume = () => {
    if (frame !== 0 || !running()) return
    last = performance.now()
    frame = requestAnimationFrame(tick)
  }
  const pause = () => {
    if (frame !== 0) cancelAnimationFrame(frame)
    frame = 0
  }
  const onVisibility = () => (running() ? resume() : pause())
  document.addEventListener('visibilitychange', onVisibility)
  resume()
  return {
    setVisible(next) {
      visible = next
      onVisibility()
    },
    stop() {
      stopped = true
      pause()
      document.removeEventListener('visibilitychange', onVisibility)
    },
  }
}
