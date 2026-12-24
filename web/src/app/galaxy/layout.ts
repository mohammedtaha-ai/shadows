// One job: where every body sits. Positions come from the hierarchy and sibling order
// alone, so a project looks the same every day, and an item added after its siblings
// takes a free place without moving them.

import type { GalaxyNode } from '@/api/galaxy'
import { CORE_ID, type Model } from './model'

export type Vec = [number, number, number]

export type Body = {
  id: string
  kind: string
  position: Vec
  radius: number
  /** How far its own orbits reach: what a camera frames. */
  extent: number
}

export type Orbit = { center: Vec; radius: number; tilt: [number, number] }

export type Layout = { bodies: Map<string, Body>; orbits: Orbit[]; radius: number }

const GOLDEN = Math.PI * (3 - Math.sqrt(5))

function hash(text: string): number {
  let h = 2166136261
  for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 16777619)
  return (h >>> 0) / 4294967296
}

function sizeOf(node: GalaxyNode, depth: number): number {
  if (node.id === CORE_ID) return 2.1
  if (node.kind === 'part') return depth <= 1 ? 1.6 : 1.05
  if (node.kind === 'task') return 0.24
  if (node.kind === 'plan') return 0.75
  if (node.kind === 'outcome') return 0.68
  return 0.48
}

/** The `i`th of `capacity` places round a ring, a power of two, filled so that any
 * number of them is spread out and a later one never moves an earlier one. */
function spread(i: number, capacity: number): number {
  let reversed = 0
  for (let bit = 1, value = i; bit < capacity; bit *= 2, value = Math.floor(value / 2)) reversed = reversed * 2 + (value % 2)
  return reversed / capacity
}

type Slot = { radius: number; angle: number }

const MOON_CELL = 0.62

/** The moons' shells outward from a body of `inner`. */
function shells(count: number, inner: number, phase: number): Slot[] {
  const slots: Slot[] = []
  for (let ring = 0; slots.length < count; ring++) {
    const radius = inner + 0.5 + MOON_CELL * ring
    const capacity = 2 ** Math.floor(Math.log2(Math.max(1, Math.floor((2 * Math.PI * radius) / MOON_CELL))))
    const turn = (phase + ring * 0.19) * 2 * Math.PI
    for (let i = 0; i < capacity && slots.length < count; i++) {
      slots.push({ radius, angle: turn + spread(i, capacity) * 2 * Math.PI })
    }
  }
  return slots
}

/**
 * Places circles of the given sizes round a centre of size `inner`, one at a time, each
 * on the nearest orbit with room for it beside those already placed. An orbit is a whole
 * number of steps out, so neighbours share them.
 */
function orbitSlots(sizes: number[], inner: number, phase: number, step: number): Slot[] {
  const taken: [x: number, z: number, size: number][] = []
  // The smallest size each orbit has already turned away: nothing as large will fit later.
  const full = new Map<number, number>()
  return sizes.map((size, index) => {
    const base = phase * 2 * Math.PI + index * GOLDEN
    for (let orbit = Math.ceil((inner + size) / step); ; orbit++) {
      if (size >= (full.get(orbit) ?? Infinity)) continue
      const radius = orbit * step
      for (let k = 0; k < 36; k++) {
        const angle = base + k * GOLDEN
        const x = Math.cos(angle) * radius
        const z = Math.sin(angle) * radius
        if (taken.every(t => (t[0] - x) ** 2 + (t[1] - z) ** 2 >= (t[2] + size) ** 2)) {
          taken.push([x, z, size])
          return { radius, angle }
        }
      }
      full.set(orbit, size)
    }
  })
}

type Plan = { node: GalaxyNode; radius: number; extent: number; placed: { child: Plan; slot: Slot }[]; rings: number[] }

/** Room a child keeps round itself, growing in steps so a small addition inside it rarely moves it. */
const room = (child: Plan) => Math.ceil((child.extent + (child.node.kind === 'part' ? 0.7 : 0.38)) * 2) / 2

function measure(model: Model, node: GalaxyNode, depth: number, visited: Set<string>): Plan {
  visited.add(node.id)
  const radius = sizeOf(node, depth)
  const children = (model.children.get(node.id) ?? []).filter(c => !visited.has(c.id))
    .map(c => measure(model, c, c.kind === 'part' ? depth + 1 : depth, visited))
  const moons = children.filter(c => c.node.kind === 'task')
  const others = children.filter(c => c.node.kind !== 'task')
  const placed: Plan['placed'] = []
  const rings: number[] = []
  let extent = radius
  const add = (group: Plan[], slots: Slot[]) => group.forEach((child, i) => {
    const slot = slots[i]!
    placed.push({ child, slot })
    if (!rings.includes(slot.radius)) rings.push(slot.radius)
    extent = Math.max(extent, slot.radius + child.extent)
  })
  const phase = hash(node.id)
  add(moons, shells(moons.length, radius, phase))
  if (others.length > 0) add(others, orbitSlots(others.map(room), extent + 0.3, phase + 0.11, 1.1))
  return { node, radius, extent, placed, rings }
}

export function layout(model: Model): Layout {
  const bodies = new Map<string, Body>()
  const orbits: Orbit[] = []
  const visited = new Set<string>()
  // The top-level parts are the solar systems; everything else under the project circles its centre.
  const roots = (model.children.get(CORE_ID) ?? []).filter(c => c.kind === 'part')
  for (const root of roots) visited.add(root.id)
  const centre = measure(model, model.core, 0, visited)
  for (const root of roots) visited.delete(root.id)
  const systems = roots.map(root => measure(model, root, 1, visited))

  const put = (plan: Plan, position: Vec, tilt: [number, number]) => {
    bodies.set(plan.node.id, { id: plan.node.id, kind: plan.node.kind, position, radius: plan.radius, extent: plan.extent })
    for (const radius of plan.rings) orbits.push({ center: position, radius, tilt })
    for (const { child, slot } of plan.placed) {
      const x = Math.cos(slot.angle) * slot.radius
      const z = Math.sin(slot.angle) * slot.radius
      const at = tilted([x, 0, z], tilt)
      const lean: [number, number] = [
        tilt[0] + (hash(child.node.id) - 0.5) * 0.2,
        tilt[1] + (hash(`${child.node.id}z`) - 0.5) * 0.2,
      ]
      put(child, [position[0] + at[0], position[1] + at[1], position[2] + at[2]], lean)
    }
  }
  put(centre, [0, 0, 0], [0, 0])

  let radius = centre.extent
  // Each system takes the nearest free place at its own turn, so a new one only goes further out.
  const slots = orbitSlots(systems.map(s => Math.ceil(s.extent / 2) * 2 + 0.8), centre.extent + 1.2, -0.36, 2)
  systems.forEach((system, i) => {
    const slot = slots[i]!
    const lift = (hash(system.node.id) - 0.5) * 3
    const position: Vec = [Math.cos(slot.angle) * slot.radius, lift, Math.sin(slot.angle) * slot.radius]
    put(system, position, [(hash(`${system.node.id}x`) - 0.5) * 0.26, (hash(`${system.node.id}y`) - 0.5) * 0.26])
    radius = Math.max(radius, slot.radius + system.extent)
  })
  return { bodies, orbits, radius }
}

/** Turns a point of the flat orbit plane by the orbit's lean: about x, then about z. */
export function tilted([x, y, z]: Vec, [ax, az]: [number, number]): Vec {
  const y1 = y * Math.cos(ax) - z * Math.sin(ax)
  const z1 = y * Math.sin(ax) + z * Math.cos(ax)
  return [x * Math.cos(az) - y1 * Math.sin(az), x * Math.sin(az) + y1 * Math.cos(az), z1]
}
