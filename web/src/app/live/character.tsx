// One job: the animated character, moving with the call: she listens, thinks and speaks with the
// voice's own loudness.
import { useEffect, useRef } from 'react'
import { advanceMotion, backingSize, createFrameLoop, createMotion, readFrame } from '../../../../apps/desktop/src/features/companion/animation/index.ts'
import { DEFAULT_SETTINGS, outfitOf } from '../../../../apps/desktop/src/features/companion/catalog.ts'
import { renderScene } from '../../../../apps/desktop/src/features/companion/renderer/index.ts'
import type { Expression } from '../../../../apps/desktop/src/features/companion/types.ts'
import { heardNow, type LiveCall } from './call'
import { expressionOf } from './expression'

/** How far in the picture is taken: the desktop leaves room around her, a card has none. */
const CLOSE = 1.4

export function Character({ call, color, outfit, size }: { call: LiveCall; color?: string; outfit?: string; size: number }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const latest = useRef({ call, color, outfit })
  const redraw = useRef(() => {})
  useEffect(() => { latest.current = { call, color, outfit }; redraw.current() })
  useEffect(() => {
    const element = canvas.current
    const context = element?.getContext('2d')
    if (!element || !context) return
    const viewport = { width: size * CLOSE, height: size * CLOSE, dpr: window.devicePixelRatio || 1 }
    const away = -(size * CLOSE - size) / 2
    const backing = backingSize({ width: size, height: size, dpr: viewport.dpr })
    element.width = backing.width
    element.height = backing.height
    const motion = createMotion(viewport)
    const still = matchMedia('(prefers-reduced-motion: reduce)')
    let heard: { at: number; expression: Expression } | null = null
    const loop = createFrameLoop({ request: callback => requestAnimationFrame(callback), cancel: id => cancelAnimationFrame(id) }, seconds => {
      const { call, color, outfit } = latest.current
      const sound = heardNow()
      let expression = expressionOf(call, sound)
      // A breath between two words does not change her face.
      const now = performance.now()
      if (expression === 'listening' || expression === 'speaking') heard = { at: now, expression }
      else if (heard !== null && now - heard.at < 500 && call.phase === 'talking') expression = heard.expression
      const input = {
        viewport, color, outfit: outfitOf(outfit), scene: 'studio' as const, pointer: null, direction: null, perch: null,
        settings: { ...DEFAULT_SETTINGS, showPedestal: size > 120 },
        presentation: { expression, statusText: '', message: null },
        voice: sound.voice ? sound.loudness : 0,
      }
      if (seconds > 0) advanceMotion(motion, seconds, input)
      context.setTransform(viewport.dpr, 0, 0, viewport.dpr, 0, 0)
      context.clearRect(0, 0, size, size)
      context.translate(away, away)
      renderScene(context, readFrame(motion, input), input.settings)
    })
    const settle = () => {
      if (still.matches) { loop.stop(); loop.invalidate() } else loop.start()
    }
    redraw.current = () => { if (still.matches) loop.invalidate() }
    settle()
    still.addEventListener('change', settle)
    return () => { redraw.current = () => {}; still.removeEventListener('change', settle); loop.dispose() }
  }, [size])
  return <canvas ref={canvas} aria-hidden className="shrink-0" style={{ width: size, height: size }} />
}
