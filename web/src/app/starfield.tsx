// One job: the still field of small stars behind a new conversation.

/** Drawn once for the widest window and cropped to the pane, so resizing never
 * moves a star. */
const WIDTH = 2560
const HEIGHT = 1440
const STEP = 9

/** Every visit gets the same sky: a fixed seed, no clock and no `Math.random`. */
function seeded(seed: number): () => number {
  let state = seed
  return () => {
    state = (state + 0x6d2b79f5) | 0
    let mixed = Math.imul(state ^ (state >>> 15), 1 | state)
    mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4_294_967_296
  }
}

/** One path of zero-length strokes: with round caps each draws one dot, so a
 * thousand stars cost one element. Fewer fall toward the foot of the page. */
function dots(seed: number, count: number): string {
  const next = seeded(seed)
  let path = ''
  for (let i = 0; i < count; i++) {
    const x = Math.floor((next() * WIDTH) / STEP) * STEP
    const y = Math.floor((next() ** 1.35 * HEIGHT) / STEP) * STEP
    path += `M${x} ${y}h0`
  }
  return path
}

const SMALL = dots(7, 720)
const LARGE = dots(41, 190)

export function Starfield() {
  return (
    <div aria-hidden data-starfield className="pointer-events-none absolute inset-0 -z-10 flex justify-center overflow-hidden">
      <svg width={WIDTH} height={HEIGHT} viewBox={`0 0 ${WIDTH} ${HEIGHT}`} focusable="false" fill="none" strokeLinecap="round" className="shrink-0 stroke-star">
        <path d={SMALL} strokeWidth="1.5" />
        <path d={LARGE} strokeWidth="2.75" />
      </svg>
    </div>
  )
}
