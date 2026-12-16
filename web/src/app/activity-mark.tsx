// One job: NYLRA drawn as inline SVG, sized for a label or a transcript row.

import { useId } from 'react'
import { leaf, type Piece } from './activity-geometry'

function outline(piece: Piece): string {
  let d = `M${piece[0]} ${piece[1]}`
  for (let i = 2; i < piece.length; i += 2) d += ` L${piece[i]} ${piece[i + 1]}`
  return `${d} Z`
}

/** The NYLRA mark. Decorative: the text beside it names the state. */
export function ActivityMark({ state, size = 33 }: { state: 'idle'; size?: number }): React.JSX.Element {
  const gradient = `${useId()}-fill`
  return (
    <svg
      viewBox="-64 -64 128 128" width={size} height={size} aria-hidden focusable="false"
      data-activity={state} className="shrink-0"
    >
      <defs>
        <linearGradient id={gradient} gradientUnits="userSpaceOnUse" x1="30" y1="-56" x2="-26" y2="58">
          <stop offset="0" style={{ stopColor: 'var(--nylra-hi)' }} />
          <stop offset=".5" style={{ stopColor: 'var(--nylra-mid)' }} />
          <stop offset="1" style={{ stopColor: 'var(--nylra-lo)' }} />
        </linearGradient>
      </defs>
      <g fill={`url(#${gradient})`} stroke={`url(#${gradient})`} strokeWidth=".6" strokeLinejoin="round">
        {leaf.map((piece, i) => <path key={i} d={outline(piece)} />)}
      </g>
    </svg>
  )
}
