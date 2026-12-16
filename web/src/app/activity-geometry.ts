// One job: NYLRA's four-piece silhouette as normalized coordinates, centered on the
// origin so the pieces can later morph into other shapes point by point.

/** Eight x,y pairs, drawn in order as one closed outline. */
export type Piece = readonly [
  number, number, number, number, number, number, number, number,
  number, number, number, number, number, number, number, number,
]

/** The intact mark: two leaves, each cut by a slash; fitted to the reference artwork. */
export const leaf: readonly [Piece, Piece, Piece, Piece] = [
  [-25, 50, -41, 21, -41, 0, -40, -10, -34, -13, -15, -8, -34, 3, -22, 27],
  [-34, -13, -10, -25, 9, -38, -22, 39, -21, 9, -15, -8, -26, -9, -31, -10],
  [-20, 56, 0, 1, 18, -28, 41, -56, 27, -21, 15, 2, -9, 35, -14, 46],
  [-20, 56, -9, 35, 21, 14, 27, -21, 41, -56, 41, -13, 33, 23, 18, 36],
]

const rect = (x: number, y: number, w: number, h: number): Piece =>
  [x, y, x + w / 2, y, x + w, y, x + w, y + h / 2, x + w, y + h, x + w / 2, y + h, x, y + h, x, y + h / 2]

const turn = (x: number, y: number, degrees: number): readonly [number, number] => {
  const r = (degrees * Math.PI) / 180
  return [x * Math.cos(r) - y * Math.sin(r), x * Math.sin(r) + y * Math.cos(r)]
}

const pieceOf = (source: readonly number[]): Piece => source as unknown as Piece

/** The pen's lean, in degrees; the nib group is drawn in this rotated frame. */
export const PEN_LEAN = 43

/** Where the pen's tip sits once the pen is drawn at its lean. */
export const penTip = turn(0, 64, PEN_LEAN)

type Pose = readonly [Piece, Piece, Piece, Piece]

const pen: Pose = [
  [-1, 64, -13, 40, -9, 30, 0, 30, 9, 30, 13, 40, 1, 64, 0, 64],
  [-12, 28, -12, 21, -10, 19, 10, 19, 12, 21, 12, 28, 10, 29, -10, 29],
  [-10, 18, -12, -34, -12, -40, 0, -40, 0, -10, 0, 18, -4, 18, -8, 18],
  [0, 18, 0, -40, -12, -40, -11, -51, 0, -56, 12, -52, 12, -39, 10, 18],
]

/** Each pose the leaf turns into; every one keeps four pieces of eight points. */
export const poses = {
  tool: [
    [-22, 25, -49, 0, -23, -25, -17, -18, -35, 0, -17, 18, -20, 22, -21, 24],
    [-15, 33, -4, 1, 7, -31, 12, -31, 15, -30, 4, 2, -7, 34, -12, 34],
    [17, -18, 23, -25, 49, 0, 36, 1, 35, 0, 29, -6, 23, -12, 19, -16],
    [17, 18, 35, 0, 39, -3, 49, 0, 23, 25, 21, 23, 19, 21, 18, 20],
  ] satisfies Pose,
  writing: pen.map((p) => {
    const out: number[] = []
    for (let i = 0; i < p.length; i += 2) out.push(...turn(p[i]!, p[i + 1]!, PEN_LEAN))
    return pieceOf(out)
  }) as unknown as Pose,
  completed: [
    [-44, 0, -36, -8, -21, 7, -27, 17, -32, 12, -37, 7, -40, 4, -43, 1],
    [-27, 17, -21, 7, -13, 15, -6, 22, -13, 30, -18, 26, -22, 22, -25, 19],
    [-13, 30, -13, 15, 12, -10, 20, -2, 10, 8, 2, 16, -6, 24, -10, 28],
    [12, -10, 36, -34, 44, -26, 20, -2, 18, -4, 16, -6, 14, -8, 13, -9],
  ] satisfies Pose,
  waiting: [
    rect(-32, -42, 64, 7),
    [-28, -31, 28, -31, 25, -20, 4, 0, 25, 20, 13, 20, -4, 1, -25, -20],
    [-25, 20, -4, 0, -25, -20, -14, -20, 4, 0, 25, 20, 28, 31, -28, 31],
    rect(-32, 35, 64, 7),
  ] satisfies Pose,
  error: [rect(-7, -41, 14, 20), rect(-7, -21, 14, 18), rect(-7, -3, 14, 15), rect(-8, 23, 16, 16)] satisfies Pose,
}

/** The ink line the pen writes, sampled from a smooth path; half the reference size so the whole pen stays in view. */
const inkPoints: readonly number[] = [
  -47.5, 26.5, -45.6, 26.2, -43.8, 25.5, -42.1, 24.5, -40.5, 23.4, -38.9, 22.2, -37.4, 21, -36, 19.6, -34.5, 18.3,
  -33.1, 17, -31.7, 15.6, -30.3, 14.2, -28.9, 12.9, -27.4, 11.6, -25.7, 10.8, -25.6, 12.6, -26.2, 14.5, -26.8, 16.3,
  -27.6, 18.1, -28.4, 19.9, -29.3, 21.6, -30.2, 23.4, -31.1, 25.1, -32, 26.8, -32.9, 28.5, -33.8, 30.3, -34.6, 32.1,
  -34.2, 33.6, -32.4, 32.9, -30.7, 31.8, -29.2, 30.6, -27.6, 29.5, -26.1, 28.2, -24.8, 26.8, -23.3, 25.4, -21.9, 24.1,
  -20.5, 22.8, -19, 21.5, -17.4, 20.3, -15.7, 19.4, -15.6, 21, -16.4, 22.8, -17.2, 24.6, -17.8, 26.4, -16.6, 27.6,
  -14.8, 27.1, -13, 26.3, -11.3, 25.3, -9.6, 24.3, -8, 23.2, -6.7, 23.2, -5.4, 24.7, -3.6, 25.4, -1.7, 25.4, 0.2, 24.9,
  2.1, 24.2, 3.8, 23.4, 5.7, 22.7, 7.6, 22.6, 9.2, 23.6, 10.2, 25.3, 11.9, 26.1, 13.8, 25.7, 15.7, 25, 17.5, 24.4,
  19.4, 23.8, 21.3, 23.4, 23.2, 23.1, 25.2, 22.9, 27.1, 22.8, 29.1, 22.8, 31, 22.9, 33, 23,
]

export const strokePath = (() => {
  let d = `M${inkPoints[0]} ${inkPoints[1]}`
  for (let i = 2; i < inkPoints.length; i += 2) d += ` L${inkPoints[i]} ${inkPoints[i + 1]}`
  return d
})()

const inkLengths: readonly number[] = (() => {
  const out = [0]
  for (let i = 2; i < inkPoints.length; i += 2) {
    out.push(out[out.length - 1]! + Math.hypot(inkPoints[i]! - inkPoints[i - 2]!, inkPoints[i + 1]! - inkPoints[i - 1]!))
  }
  return out
})()

/** The point a fraction of the way along the ink line, by its length. */
export function strokePoint(fraction: number): readonly [number, number] {
  const f = Math.min(1, Math.max(0, fraction))
  const target = f * inkLengths[inkLengths.length - 1]!
  let i = 1
  while (i < inkLengths.length - 1 && inkLengths[i]! < target) i++
  const span = inkLengths[i]! - inkLengths[i - 1]!
  const k = span === 0 ? 0 : (target - inkLengths[i - 1]!) / span
  const a = (i - 1) * 2
  return [inkPoints[a]! + (inkPoints[a + 2]! - inkPoints[a]!) * k, inkPoints[a + 1]! + (inkPoints[a + 3]! - inkPoints[a + 1]!) * k]
}
