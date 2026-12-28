// One job: the three-dimensional view and the pointer that moves over it.

import { useCallback, useMemo, useRef, useState } from 'react'
import { useColors } from './colors'
import { layout } from './layout'
import { matches, type Filter, type Model } from './model'
import { Names } from './names'
import { namedNodes } from './naming'
import { Scene } from './scene'

export function Stage({ model, filter, selected, focus, covered, onPick, onOpen }: {
  model: Model
  filter: Filter
  selected: string | null
  focus: { id: string | null; nonce: number }
  covered: { side: number; bottom: number }
  onPick: (id: string | null) => void
  onOpen: (id: string) => void
}) {
  const colors = useColors()
  const placed = useMemo(() => layout(model), [model])
  const faded = useMemo(() => new Set(model.nodes.filter(n => !matches(filter, n)).map(n => n.id)), [model, filter])
  const [hovered, setHovered] = useState<string | null>(null)
  const still = useMemo(() => window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false, [])
  const labels = useRef<HTMLDivElement>(null)
  const picker = useRef<((x: number, y: number) => string | null) | null>(null)
  const onPicker = useCallback((pick: ((x: number, y: number) => string | null) | null) => { picker.current = pick }, [])
  const pressed = useRef<{ x: number; y: number } | null>(null)
  const names = useMemo(() => namedNodes(model, selected, hovered), [model, selected, hovered])

  return (
    <div
      className={`absolute inset-0 touch-none select-none ${hovered ? 'cursor-pointer' : 'cursor-grab active:cursor-grabbing'}`}
      onPointerDown={e => { pressed.current = e.button === 0 ? { x: e.clientX, y: e.clientY } : null }}
      onPointerMove={e => {
        // While a drag turns the view there is nothing to point at.
        if (e.buttons === 0) setHovered(picker.current?.(e.clientX, e.clientY) ?? null)
      }}
      onPointerLeave={() => setHovered(null)}
      onDoubleClick={e => {
        const id = picker.current?.(e.clientX, e.clientY)
        if (id) onOpen(id)
      }}
      onPointerUp={e => {
        const from = pressed.current
        pressed.current = null
        if (from && Math.hypot(e.clientX - from.x, e.clientY - from.y) < 6) onPick(picker.current?.(e.clientX, e.clientY) ?? null)
      }}
    >
      <Scene model={model} layout={placed} colors={colors} selected={selected} faded={faded} focus={focus}
        still={still} covered={covered} labels={labels} onPicker={onPicker} />
      <div ref={labels} aria-hidden className="pointer-events-none absolute inset-0 overflow-hidden">
        <Names nodes={names} selected={selected} hovered={hovered} />
      </div>
    </div>
  )
}
