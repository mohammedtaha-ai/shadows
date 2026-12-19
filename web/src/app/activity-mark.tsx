// One job: NYLRA drawn as inline SVG, still or animated, sized for a label or a transcript row.

import { useEffect, useId, useRef } from 'react'
import { useReducedMotion } from 'motion/react'
import { strokePath } from './activity-geometry'
import {
  dustAt, durationMs, isResult, sampleActivity, startClock,
  type ActivityFrame, type ActivityState,
} from './activity-motion'

export type { ActivityState }

export interface ActivityMarkProps {
  state: ActivityState
  /** CSS pixels, square. At 20 or less the mark is a still silhouette. */
  size?: number
  /** Playback rate; 1.25 is the product default. */
  speed?: number
  /** A controlled position in the state's interval; the mark then runs no clock. */
  progress?: number
  /** `live` plays on its own, `still` shows the middle pose, `preview` also plays the return. */
  mode?: 'live' | 'still' | 'preview'
}

const DUST = 24
const n = (value: number) => value.toFixed(2)
const outline = (p: readonly number[]) => {
  let d = `M${n(p[0]!)} ${n(p[1]!)}`
  for (let i = 2; i < p.length; i += 2) d += `L${n(p[i]!)} ${n(p[i + 1]!)}`
  return `${d}Z`
}
const place = (frame: ActivityFrame) =>
  `translate(${n(frame.x)} ${n(frame.y)}) rotate(${n(frame.rotation)}) scale(${n(frame.scale)})`

/** The parts a running clock rewrites, found once. */
function parts(svg: SVGSVGElement) {
  const all = (name: string) => [...svg.querySelectorAll<SVGElement>(`[data-part="${name}"]`)]
  const one = (name: string) => svg.querySelector<SVGElement>(`[data-part="${name}"]`)
  return { pieces: all('piece'), object: one('object'), nib: one('nib'), ink: one('ink'), orbit: one('orbit'), dust: all('dust') }
}

function paint(found: ReturnType<typeof parts>, frame: ActivityFrame) {
  found.pieces.forEach((el, i) => {
    el.setAttribute('d', outline(frame.pieces[i]!))
    const m = frame.moves[i]!
    el.setAttribute('transform', `translate(${n(m.x)} ${n(m.y)}) rotate(${n(m.turn)})`)
  })
  found.object?.setAttribute('transform', place(frame))
  found.object?.style.setProperty('filter', `hue-rotate(${n(frame.tint)}deg)`)
  found.nib?.setAttribute('opacity', n(frame.pen))
  found.ink?.setAttribute('stroke-dashoffset', n(1 - frame.stroke))
  found.ink?.setAttribute('opacity', n(frame.strokeOpacity))
  found.orbit?.setAttribute('opacity', n(frame.orbit))
  found.orbit?.setAttribute('transform', `rotate(${n(frame.orbitTurn)})`)
  found.dust.forEach((el, i) => {
    const d = dustAt(i, frame)
    el.setAttribute('cx', n(d.x))
    el.setAttribute('cy', n(d.y))
    el.setAttribute('opacity', n(d.opacity))
  })
}

/** The NYLRA mark. Decorative: the text beside it names the state. */
export function ActivityMark(props: ActivityMarkProps): React.JSX.Element {
  // A new state starts its own interval from the beginning.
  return <Mark key={props.state} {...props} />
}

function Mark({ state, size = 33, speed = 1.25, progress, mode = 'live' }: ActivityMarkProps): React.JSX.Element {
  const id = useId().replace(/[^a-zA-Z0-9_-]/g, '')
  const reduced = useReducedMotion()
  const svg = useRef<SVGSVGElement>(null)
  const compact = size <= 20
  const controlled = progress !== undefined
  const quiet = state === 'idle' || mode === 'still' || reduced === true || compact
  const preview = mode === 'preview'
  const start = controlled ? Math.min(1, Math.max(0, progress)) : quiet ? 0.5 : 0
  const frame = sampleActivity(state, start, preview, compact)

  useEffect(() => {
    const el = svg.current
    if (!el || quiet || controlled) return
    const found = parts(el)
    const clock = startClock({
      durationMs: durationMs(state, speed),
      repeat: !isResult(state),
      onProgress: (p) => paint(found, sampleActivity(state, p, false)),
    })
    const watcher = typeof IntersectionObserver === 'undefined' ? null
      : new IntersectionObserver((entries) => clock.setVisible(entries[entries.length - 1]!.isIntersecting))
    watcher?.observe(el)
    return () => { watcher?.disconnect(); clock.stop() }
  }, [state, speed, quiet, controlled])

  const half = compact ? 64 : 90
  const fill = `${id}-fill`
  const ink = `${id}-ink`
  const star = `${id}-star`
  const bloom = `${id}-bloom`
  const body = `${id}-body`
  const line = `${id}-line`
  const pieces = frame.pieces.map((piece, i) => {
    const m = frame.moves[i]!
    return <path key={i} data-part="piece" d={outline(piece)} transform={`translate(${n(m.x)} ${n(m.y)}) rotate(${n(m.turn)})`} />
  })
  return (
    <svg
      ref={svg} viewBox={`${-half} ${-half} ${half * 2} ${half * 2}`} width={size} height={size}
      aria-hidden focusable="false" data-activity={state} className="shrink-0"
    >
      <defs>
        <linearGradient id={fill} gradientUnits="userSpaceOnUse" x1="30" y1="-56" x2="-26" y2="58">
          <stop offset="0" style={{ stopColor: 'var(--nylra-hi)' }} />
          <stop offset=".5" style={{ stopColor: 'var(--nylra-mid)' }} />
          <stop offset="1" style={{ stopColor: 'var(--nylra-lo)' }} />
        </linearGradient>
        {!compact && (
          <>
            <linearGradient id={ink}>
              <stop offset="0" style={{ stopColor: 'var(--nylra-lo)' }} />
              <stop offset=".55" style={{ stopColor: 'var(--nylra-hi)' }} />
              <stop offset="1" style={{ stopColor: 'var(--nylra-mid)' }} />
            </linearGradient>
            <radialGradient id={star}>
              <stop offset="0" style={{ stopColor: 'var(--nylra-spark)' }} />
              <stop offset=".2" style={{ stopColor: 'var(--nylra-hi)' }} />
              <stop offset="1" style={{ stopColor: 'var(--nylra-hi)', stopOpacity: 0 }} />
            </radialGradient>
            <filter id={bloom} x="-80%" y="-80%" width="260%" height="260%"><feGaussianBlur stdDeviation="3" /></filter>
          </>
        )}
      </defs>
      {!compact && (
        <>
          <g data-part="orbit" fill="none" strokeWidth=".6" opacity={n(frame.orbit)}
            transform={`rotate(${n(frame.orbitTurn)})`} style={{ stroke: `url(#${ink})` }}>
            <ellipse rx="70" ry="30" transform="rotate(-32)" opacity=".32" />
            <ellipse rx="70" ry="30" transform="rotate(32)" opacity=".18" />
            <circle cx="-60" cy="38" r="1.6" style={{ fill: 'var(--nylra-spark)', stroke: 'none' }} />
            <circle cx="60" cy="-38" r="1.4" style={{ fill: 'var(--nylra-spark)', stroke: 'none' }} />
          </g>
          <g style={{ fill: 'var(--nylra-hi)' }}>
            {Array.from({ length: DUST }, (_, i) => {
              const d = dustAt(i, frame)
              return <circle key={i} data-part="dust" r={0.45 + (i % 4) * 0.24} cx={n(d.x)} cy={n(d.y)} opacity={n(d.opacity)} />
            })}
          </g>
          <g fill="none" strokeLinecap="round">
            <path
              id={line} data-part="ink" d={strokePath} pathLength={1} strokeWidth="1.3"
              strokeDasharray="1 1" strokeDashoffset={n(1 - frame.stroke)} opacity={n(frame.strokeOpacity)}
              style={{ stroke: `url(#${ink})` }}
            />
            <use href={`#${line}`} filter={`url(#${bloom})`} strokeWidth="2.6" />
          </g>
        </>
      )}
      <g data-part="object" transform={place(frame)} style={{ filter: `hue-rotate(${n(frame.tint)}deg)` }}>
        {!compact && <use href={`#${body}`} filter={`url(#${bloom})`} opacity=".38" />}
        <g id={body} strokeWidth=".6" strokeLinejoin="round" style={{ fill: `url(#${fill})`, stroke: `url(#${fill})` }}>
          {pieces}
        </g>
        <g data-part="nib" transform="rotate(43)" opacity={n(frame.pen)}>
          <path d="M0 64V47" strokeWidth="1.45" style={{ stroke: 'var(--nylra-nib)' }} />
          <circle cy="46" r="2.5" style={{ fill: 'var(--nylra-nib)' }} />
          <path d="M-6 15V-37Q-6 -46 0 -47" fill="none" strokeWidth="1.3" opacity=".7" style={{ stroke: 'var(--nylra-spark)' }} />
          <path d="M-11 24H11" strokeWidth="2" style={{ stroke: 'var(--nylra-spark)' }} />
          {!compact && <circle cy="64" r="8" style={{ fill: `url(#${star})` }} />}
        </g>
      </g>
    </svg>
  )
}
