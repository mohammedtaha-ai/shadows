import { expect, it } from 'vitest'
import { galaxyFixture } from '@/test/galaxy-fixture'
import { layout } from './layout'
import { buildModel } from './model'

it('draws a project the same way again, and a new item moves nothing already there', () => {
  const galaxy = galaxyFixture()
  const before = layout(buildModel(galaxy))
  expect(layout(buildModel(galaxy)).bodies).toEqual(before.bodies)
  const added = { ...galaxy, nodes: [...galaxy.nodes,
    { id: 'screen:new', kind: 'screen', parent: 'part:frontend', title: 'New', state: 'idea' as const, progress: null, ref: {} }] }
  const after = layout(buildModel(added))
  for (const [id, body] of before.bodies) expect(after.bodies.get(id)!.position, id).toEqual(body.position)
})

it('keeps solar systems and bodies apart, with thousands of tasks too', () => {
  for (const perPlan of [12, 400]) {
    const galaxy = galaxyFixture(perPlan)
    const { bodies } = layout(buildModel(galaxy))
    expect(bodies.size).toBe(galaxy.nodes.length + 1)
    const all = [...bodies.values()]
    const gap = (a: (typeof all)[number], b: (typeof all)[number]) =>
      Math.hypot(a.position[0] - b.position[0], a.position[2] - b.position[2])
    const systems = galaxy.nodes.filter(n => n.kind === 'part' && n.parent === null).map(n => bodies.get(n.id)!)
    for (const [i, a] of systems.entries()) for (const b of systems.slice(i + 1)) {
      expect(gap(a, b)).toBeGreaterThan(a.extent + b.extent)
    }
    const planets = all.filter(b => b.kind !== 'task')
    for (const [i, a] of planets.entries()) for (const b of planets.slice(i + 1)) {
      expect(gap(a, b), `${a.id} ${b.id}`).toBeGreaterThan((a.radius + b.radius) * 0.9)
    }
  }
})
