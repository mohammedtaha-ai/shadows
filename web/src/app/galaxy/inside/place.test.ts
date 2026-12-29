import { expect, it } from 'vitest'
import { galaxyFixture } from '@/test/galaxy-fixture'
import { buildModel } from '../model'
import { placePart, placeRoot, type Drawing } from './place'
import { partScope, rootScope, type Facts } from './scope'

const overlaps = (drawing: Drawing) => drawing.cards.flatMap((a, i) => drawing.cards.slice(i + 1)
  .filter(b => a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height)
  .map(b => `${a.id} over ${b.id}`))

const facts: Facts = { contents: new Map(), parts: [], standards: [], elements: [] }

// A card laid over another is what a person cannot read.
it.each([320, 744, 1080])('no card of a drawing %i wide lies over another', width => {
  const model = buildModel(galaxyFixture())
  expect(overlaps(placeRoot(rootScope(model, facts), width))).toEqual([])
  for (const part of model.nodes.filter(node => node.kind === 'part')) {
    const scope = partScope(model, part, facts)
    expect(overlaps(placePart(part, 'What it does', 'backend', scope, width))).toEqual([])
  }
})
