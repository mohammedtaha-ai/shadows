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
