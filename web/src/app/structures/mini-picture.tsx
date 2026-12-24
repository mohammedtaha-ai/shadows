// One job: a structure's shape at a glance, for a card: parts as boxes, layers as bars.
import { useMemo } from 'react'
import type { StructureContent } from '@/api/structures'
import { layoutStructure } from './layout'

export function MiniPicture({ content }: { content: StructureContent }) {
  const { boxes, width, height } = useMemo(() => layoutStructure(content), [content])
  return <svg aria-hidden viewBox={`-4 -4 ${width + 8} ${height + 8}`} className="h-24 w-full" preserveAspectRatio="xMidYMid meet">
    {boxes.map(box => <g key={box.name}>
      <rect x={box.x} y={box.y} width={box.width} height={box.height} rx={18} strokeWidth={3} className="fill-muted/60 stroke-border" />
      {box.layers.map(layer => <rect key={layer.key} x={box.x + layer.x} y={box.y + layer.y} width={layer.width} height={layer.height} rx={10} className="fill-accent-line/55" />)}
    </g>)}
  </svg>
}
