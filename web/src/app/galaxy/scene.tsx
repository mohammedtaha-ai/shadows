// One job: drawing the laid-out project in three dimensions — bodies, orbits, links —
// with its camera, its picking and the placing of its HTML labels.

import { CameraControls, Line } from '@react-three/drei'
import type CameraControlsImpl from 'camera-controls'
import { Canvas, useFrame, useThree } from '@react-three/fiber'
import { useEffect, useLayoutEffect, useMemo, useRef, type RefObject } from 'react'
import * as THREE from 'three'
import type { Colors } from './colors'
import type { Body, Layout, Vec } from './layout'
import { tilted } from './layout'
import { CORE_ID, type Model } from './model'
import { bodyFragment, bodyVertex, glowFragment, glowVertex, hazeFragment, hazeVertex } from './shaders'

const FOV = 38
const ELEVATION = 0.92

type Pick = (x: number, y: number) => string | null

export type SceneProps = {
  model: Model
  layout: Layout
  colors: Colors
  selected: string | null
  /** Ids the filter fades and picking ignores. */
  faded: ReadonlySet<string>
  /** Which body the camera flies to; a new `nonce` flies again. */
  focus: { id: string | null; nonce: number }
  still: boolean
  /** How much of the view the side card covers, in pixels from its edge and bottom. */
  covered: { side: number; bottom: number }
  labels: RefObject<HTMLDivElement | null>
  onPicker: (pick: Pick | null) => void
}

export function Scene(props: SceneProps) {
  return (
    <Canvas
      aria-hidden
      // Drawn when something changes, so a still project costs nothing.
      frameloop="demand"
      // More pixels than this cost a laptop's processor and show nothing more here.
      dpr={[1, 1.25]}
      flat
      gl={{ antialias: true, alpha: true }}
      camera={{ fov: FOV, near: 0.1, far: 4000, position: [0, 60, 60] }}
      style={{ position: 'absolute', inset: 0 }}
    >
      <Rig {...props} />
      <Backdrop {...props} />
      <Orbits {...props} />
      <Links {...props} />
      <Bodies {...props} />
      <Glows {...props} />
      <Picking {...props} />
      <Labels {...props} />
      <Pulse {...props} />
    </Canvas>
  )
}

/** A colour passed through to the shader as the theme wrote it. */
function raw(css: string): [number, number, number] {
  const color = new THREE.Color(css)
  const out = color.clone().convertLinearToSRGB()
  return [out.r, out.g, out.b]
}

type Shape = 'sun' | 'sphere' | 'outcome' | 'screen' | 'table'

const shapeOf = (kind: string): Shape =>
  kind === 'part' || kind === 'project' ? 'sun' : kind === 'outcome' || kind === 'screen' || kind === 'table' ? kind : 'sphere'

function Bodies({ model, layout, colors, faded, still }: SceneProps) {
  const groups = useMemo(() => {
    const by = new Map<Shape, Body[]>()
    for (const body of layout.bodies.values()) {
      const shape = shapeOf(body.kind)
      const list = by.get(shape)
      if (list) list.push(body)
      else by.set(shape, [body])
    }
    return [...by]
  }, [layout])
  return <>{groups.map(([shape, bodies]) => (
    <Instances key={`${shape}:${bodies.length}`} shape={shape} bodies={bodies} model={model} colors={colors} faded={faded} still={still} />
  ))}</>
}

function Instances({ shape, bodies, model, colors, faded, still }: {
  shape: Shape; bodies: Body[]; model: Model; colors: Colors; faded: ReadonlySet<string>; still: boolean
}) {
  const mesh = useRef<THREE.InstancedMesh>(null)
  const material = useRef<THREE.ShaderMaterial>(null)
  const invalidate = useThree(s => s.invalidate)
  const attributes = useMemo(() => ({
    color: new Float32Array(bodies.length * 3), pulse: new Float32Array(bodies.length), dim: new Float32Array(bodies.length),
  }), [bodies.length])
  const uniforms = useMemo(() => ({
    uTime: { value: 0 }, uSky: { value: new THREE.Vector3() }, uSun: { value: shape === 'sun' ? 1 : 0 }, uLight: { value: 0 },
  }), [shape])

  useLayoutEffect(() => {
    const target = mesh.current
    if (!target) return
    const matrix = new THREE.Matrix4()
    const turn = new THREE.Quaternion().setFromEuler(new THREE.Euler(shape === 'screen' ? -0.55 : 0, 0, 0))
    bodies.forEach((body, i) => {
      matrix.compose(new THREE.Vector3(...body.position), turn, new THREE.Vector3().setScalar(body.radius))
      target.setMatrixAt(i, matrix)
      const state = model.byId.get(body.id)!.state
      attributes.color.set(raw(colors.states[state]), i * 3)
      attributes.pulse[i] = state === 'running' && body.id !== CORE_ID && !still ? 1 : 0
      attributes.dim[i] = faded.has(body.id) ? 1 : 0
    })
    target.instanceMatrix.needsUpdate = true
    for (const name of ['aColor', 'aPulse', 'aDim']) target.geometry.getAttribute(name).needsUpdate = true
    target.computeBoundingSphere()
    material.current!.uniforms.uSky!.value.set(...raw(colors.sky))
    material.current!.uniforms.uLight!.value = colors.light ? 1 : 0
    invalidate()
  }, [bodies, model, colors, faded, still, attributes, shape, invalidate])

  useFrame(({ clock }) => { if (material.current) material.current.uniforms.uTime!.value = clock.elapsedTime })

  return (
    <instancedMesh ref={mesh} args={[undefined, undefined, bodies.length]}>
      {shape === 'screen' ? <boxGeometry args={[2.3, 1.55, 0.26]}>{instanced(attributes)}</boxGeometry>
        : shape === 'table' ? <cylinderGeometry args={[1, 1, 1.25, 20]}>{instanced(attributes)}</cylinderGeometry>
          : shape === 'outcome' ? <octahedronGeometry args={[1.35, 0]}>{instanced(attributes)}</octahedronGeometry>
            : <sphereGeometry args={[1, shape === 'sun' ? 48 : 20, shape === 'sun' ? 32 : 14]}>{instanced(attributes)}</sphereGeometry>}
      <shaderMaterial ref={material} uniforms={uniforms} vertexShader={bodyVertex} fragmentShader={bodyFragment} />
    </instancedMesh>
  )
}

function instanced(a: { color: Float32Array; pulse: Float32Array; dim: Float32Array }) {
  return <>
    <instancedBufferAttribute attach="attributes-aColor" args={[a.color, 3]} />
    <instancedBufferAttribute attach="attributes-aPulse" args={[a.pulse, 1]} />
    <instancedBufferAttribute attach="attributes-aDim" args={[a.dim, 1]} />
  </>
}

/** Soft light round the suns and whatever is running or waiting, and the rings that mark gaps and the selection. */
function Glows({ model, layout, colors, selected, faded, still }: SceneProps) {
  const material = useRef<THREE.ShaderMaterial>(null)
  const geometry = useRef<THREE.BufferGeometry>(null)
  const invalidate = useThree(s => s.invalidate)
  const { size, viewport } = useThree()
  const data = useMemo(() => {
    type Glow = { at: Vec; color: string; size: number; shape: number; pulse: number; alpha: number }
    const glows: Glow[] = []
    const soft = colors.light ? 0.55 : 1
    for (const body of layout.bodies.values()) {
      const node = model.byId.get(body.id)!
      const color = colors.states[node.state]
      const fade = faded.has(body.id) ? 0.12 : 1
      const sun = body.kind === 'part' || body.kind === 'project'
      const add = (size: number, shape: number, alpha: number, pulse = 0, tint = color) =>
        glows.push({ at: body.position, color: tint, size, shape, pulse: still ? 0 : pulse, alpha: alpha * fade })
      if (sun) add(body.radius * 7, 0, 0.55 * soft, 0, body.id === CORE_ID ? colors.accent : color)
      if (body.id !== CORE_ID && !sun) {
        if (node.state === 'running') add(body.radius * 6.5 + 0.5, 0, 0.9 * soft, 1)
        else if (node.state === 'waiting') add(body.radius * 5 + 0.4, 0, 0.7 * soft)
        else if (node.state === 'done') add(body.radius * 3.4, 0, 0.22 * soft)
      }
      if (node.state === 'gap') add(body.radius * 4.2 + 0.35, 2, 1)
      if (node.state === 'waiting') add(body.radius * 3.3 + 0.25, 1, 0.75)
      if (body.id === selected) glows.push({ at: body.position, color: colors.ink, size: body.radius * 3.8 + 0.6, shape: 1, pulse: 0, alpha: 0.9 })
    }
    return {
      position: new Float32Array(glows.flatMap(g => g.at)),
      color: new Float32Array(glows.flatMap(g => raw(g.color))),
      size: new Float32Array(glows.map(g => g.size)),
      shape: new Float32Array(glows.map(g => g.shape)),
      pulse: new Float32Array(glows.map(g => g.pulse)),
      alpha: new Float32Array(glows.map(g => g.alpha)),
    }
  }, [model, layout, colors, selected, faded, still])
  const uniforms = useMemo(() => ({ uTime: { value: 0 }, uScale: { value: 1 } }), [])
  useLayoutEffect(() => { invalidate() }, [data, invalidate])
  useFrame(({ clock }) => {
    const u = material.current?.uniforms
    if (!u) return
    u.uTime!.value = clock.elapsedTime
    u.uScale!.value = (size.height * viewport.dpr) / (2 * Math.tan((FOV * Math.PI) / 360))
  })
  return (
    <points key={data.size.length} frustumCulled={false} renderOrder={2}>
      <bufferGeometry ref={geometry}>
        <bufferAttribute attach="attributes-position" args={[data.position, 3]} />
        <bufferAttribute attach="attributes-aColor" args={[data.color, 3]} />
        <bufferAttribute attach="attributes-aSize" args={[data.size, 1]} />
        <bufferAttribute attach="attributes-aShape" args={[data.shape, 1]} />
        <bufferAttribute attach="attributes-aPulse" args={[data.pulse, 1]} />
        <bufferAttribute attach="attributes-aAlpha" args={[data.alpha, 1]} />
      </bufferGeometry>
      <shaderMaterial key={String(colors.light)} ref={material} uniforms={uniforms} vertexShader={glowVertex} fragmentShader={glowFragment}
        transparent depthWrite={false} blending={colors.light ? THREE.NormalBlending : THREE.AdditiveBlending} />
    </points>
  )
}

/** The dust far behind, and a faint disc of haze under each solar system. */
function Backdrop({ model, layout, colors }: SceneProps) {
  const stars = useMemo(() => {
    let seed = 7
    const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647
    const out = new Float32Array(900 * 3)
    for (let i = 0; i < 900; i++) {
      const u = random() * 2 - 1
      const angle = random() * Math.PI * 2
      const far = layout.radius * (4 + random() * 4)
      const flat = Math.sqrt(1 - u * u)
      out.set([Math.cos(angle) * flat * far, u * far, Math.sin(angle) * flat * far], i * 3)
    }
    return out
  }, [layout.radius])
  const hazes = useMemo(() => [...layout.bodies.values()]
    .filter(b => b.id === CORE_ID || (b.kind === 'part' && model.byId.get(b.id)!.parent === null))
    .map(b => ({ id: b.id, at: b.position, size: b.id === CORE_ID ? layout.radius * 2.3 : b.extent * 2.5 })), [model, layout])
  return (
    <>
      <points key={stars.length} frustumCulled={false}>
        <bufferGeometry><bufferAttribute attach="attributes-position" args={[stars, 3]} /></bufferGeometry>
        <pointsMaterial size={1.4} sizeAttenuation={false} color={colors.ink} transparent opacity={colors.light ? 0.16 : 0.34} depthWrite={false} />
      </points>
      {hazes.map(h => (
        <mesh key={h.id} position={[h.at[0], h.at[1] - 0.6, h.at[2]]} rotation={[-Math.PI / 2, 0, 0]} renderOrder={-1}>
          <planeGeometry args={[h.size, h.size]} />
          <shaderMaterial key={colors.accent} vertexShader={hazeVertex} fragmentShader={hazeFragment} transparent depthWrite={false}
            uniforms={{ uColor: { value: new THREE.Vector3(...raw(colors.accent)) }, uAlpha: { value: h.id === CORE_ID ? 0.1 : colors.light ? 0.11 : 0.15 } }} />
        </mesh>
      ))}
    </>
  )
}

function Orbits({ layout, colors }: SceneProps) {
  const points = useMemo(() => {
    const out: number[] = []
    for (const { center, radius, tilt } of layout.orbits) {
      const at = (i: number) => {
        const angle = (i / 96) * Math.PI * 2
        const p = tilted([Math.cos(angle) * radius, 0, Math.sin(angle) * radius], tilt)
        return [center[0] + p[0], center[1] + p[1], center[2] + p[2]]
      }
      for (let i = 0; i < 96; i++) out.push(...at(i), ...at(i + 1))
    }
    return new Float32Array(out)
  }, [layout])
  return (
    <lineSegments key={points.length} frustumCulled={false}>
      <bufferGeometry><bufferAttribute attach="attributes-position" args={[points, 3]} /></bufferGeometry>
      <lineBasicMaterial color={colors.accent} transparent opacity={colors.light ? 0.2 : 0.15} depthWrite={false} />
    </lineSegments>
  )
}

/** A link's arc, lifted above the plane in proportion to how far it reaches. */
function arc(from: Vec, to: Vec, steps: number): THREE.Vector3[] {
  const a = new THREE.Vector3(...from)
  const b = new THREE.Vector3(...to)
  const middle = a.clone().add(b).multiplyScalar(0.5)
  middle.y += a.distanceTo(b) * 0.32 + 0.3
  return new THREE.QuadraticBezierCurve3(a, middle, b).getPoints(steps)
}

/** Every link faintly; the selected body's brighter, pointing where they go. */
function Links({ model, layout, colors, selected, faded }: SceneProps) {
  const { faint, strong } = useMemo(() => {
    const faint: number[] = []
    const strong: { key: string; points: THREE.Vector3[]; color: string }[] = []
    for (const link of model.links) {
      const from = layout.bodies.get(link.from)
      const to = layout.bodies.get(link.to)
      if (!from || !to) continue
      const picked = selected !== null && (link.from === selected || link.to === selected)
      if (picked) {
        const other = model.byId.get(link.from === selected ? link.to : link.from)!
        strong.push({ key: `${link.kind}:${link.from}:${link.to}`, points: arc(from.position, to.position, 40), color: colors.states[other.state] })
      } else if (!faded.has(link.from) && !faded.has(link.to)) {
        const points = arc(from.position, to.position, 14)
        for (let i = 1; i < points.length; i++) faint.push(...points[i - 1]!.toArray(), ...points[i]!.toArray())
      }
    }
    return { faint: new Float32Array(faint), strong }
  }, [model, layout, colors, selected, faded])
  return (
    <>
      <lineSegments key={faint.length} frustumCulled={false}>
        <bufferGeometry><bufferAttribute attach="attributes-position" args={[faint, 3]} /></bufferGeometry>
        <lineBasicMaterial color={colors.ink} transparent opacity={selected === null ? 0.07 : 0.035} depthWrite={false} />
      </lineSegments>
      {strong.map(link => {
        const at = link.points[30]!
        const heading = link.points[31]!.clone().sub(at).normalize()
        return (
          <group key={link.key}>
            {/* Many lines from one body stay readable only when each is light. */}
            <Line points={link.points} color={link.color} lineWidth={strong.length > 8 ? 1 : 2} transparent opacity={strong.length > 8 ? 0.4 : 0.85} depthWrite={false} />
            <mesh position={at} quaternion={new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0, 1, 0), heading)}>
              <coneGeometry args={[0.15, 0.42, 10]} />
              <meshBasicMaterial color={link.color} />
            </mesh>
          </group>
        )
      })}
    </>
  )
}

/** The nearest camera, looking from that side, that holds every body in a lens of those half-slopes. */
function fit(bodies: Body[], polar: number, azimuth: number, wide: number, tall: number): { target: Vec; distance: number } {
  const back = new THREE.Vector3(Math.sin(polar) * Math.sin(azimuth), Math.cos(polar), Math.sin(polar) * Math.cos(azimuth))
  const right = new THREE.Vector3(Math.cos(azimuth), 0, -Math.sin(azimuth))
  const up = back.clone().cross(right)
  const at = new THREE.Vector3()
  const low = [Infinity, Infinity, Infinity]
  const high = [-Infinity, -Infinity, -Infinity]
  for (const body of bodies) body.position.forEach((v, i) => { low[i] = Math.min(low[i]!, v); high[i] = Math.max(high[i]!, v) })
  const target = low.map((v, i) => (v + high[i]!) / 2) as Vec
  let distance = 8
  for (const body of bodies) {
    at.set(...body.position).sub(new THREE.Vector3(...target))
    const pad = body.radius * 2
    distance = Math.max(distance,
      at.dot(back) + (Math.abs(at.dot(right)) + pad) / wide, at.dot(back) + (Math.abs(at.dot(up)) + pad) / tall)
  }
  return { target, distance }
}

/** Camera distances, in the radius of a sun: at this one a sphere is about a third of the view tall. */
const SUN_ROOM = 9

/** The radius of the largest sun that a camera looking at `body` would have close by. */
function sunNear(layout: Layout, body: Body): number {
  let radius = 0
  for (const sun of layout.bodies.values()) {
    if (sun.kind !== 'part' && sun.kind !== 'project') continue
    const apart = Math.hypot(...sun.position.map((v, i) => v - body.position[i]!))
    if (apart < sun.radius * 6 + body.radius) radius = Math.max(radius, sun.radius)
  }
  return radius
}

function Rig({ layout, focus, still, covered }: SceneProps) {
  const controls = useRef<CameraControlsImpl>(null)
  const { size, invalidate } = useThree()
  const flown = useRef<string | null>(null)
  const { side, bottom } = covered
  useEffect(() => {
    const camera = controls.current
    if (!camera) return
    const first = flown.current === null
    const key = `${focus.id}:${focus.nonce}`
    const moved = flown.current !== key
    flown.current = key
    const body = focus.id === null || focus.id === CORE_ID ? undefined : layout.bodies.get(focus.id)
    const half = Math.tan((FOV * Math.PI) / 360)
    const polar = first ? Math.PI / 2 - ELEVATION : camera.polarAngle
    const azimuth = first ? 0 : camera.azimuthAngle
    // The free part of the view, and the lens that would see only it.
    const free = { width: Math.max(120, size.width - side), height: Math.max(120, size.height - bottom) }
    const tallness = (half * free.height) / size.height
    const wideness = (half * free.width) / size.height
    let target: Vec
    let distance: number
    if (body) {
      // A moon is seen among its neighbours, not filling the view.
      const reach = Math.max(body.extent * 1.05, body.radius * 6, 4.6)
      target = body.position
      distance = Math.max(reach / Math.min(wideness, tallness * 1.25), sunNear(layout, body) * SUN_ROOM)
    } else {
      ({ target, distance } = fit([...layout.bodies.values()], polar, azimuth, wideness * 0.92, tallness * 0.82))
    }
    const smooth = !still && !first
    // A change of the layout alone keeps the person's own view.
    if (moved) {
      void camera.setLookAt(
        target[0] + distance * Math.sin(polar) * Math.sin(azimuth), target[1] + distance * Math.cos(polar),
        target[2] + distance * Math.sin(polar) * Math.cos(azimuth), ...target, smooth)
    }
    // Slide the view so the body sits in the part the side card leaves free.
    const world = (2 * half * distance) / size.height
    void camera.setFocalOffset((side / 2) * world, (bottom / 2) * world, 0, smooth)
    invalidate()
  }, [focus, layout, still, side, bottom, size.width, size.height, invalidate])
  // A person who zooms by hand stops short of a sphere filling the screen too.
  const nearest = Math.max(4, ...[...layout.bodies.values()].filter(b => b.kind === 'part' || b.kind === 'project').map(b => b.radius * 5))
  return <CameraControls ref={controls} makeDefault minDistance={nearest} maxDistance={layout.radius * 6 + 20} maxPolarAngle={Math.PI * 0.9} smoothTime={still ? 0 : 0.32} dollyToCursor={false} />
}

function screenPosition(body: Body, camera: THREE.Camera, width: number, height: number, out: THREE.Vector3) {
  out.set(...body.position).applyMatrix4(camera.matrixWorldInverse)
  const depth = -out.z
  out.applyMatrix4(camera.projectionMatrix)
  const radius = (body.radius * height) / (2 * Math.max(depth, 0.1) * Math.tan((FOV * Math.PI) / 360))
  return { x: ((out.x + 1) / 2) * width, y: ((1 - out.y) / 2) * height, radius, depth }
}

/** Picks in screen space, so a moon a few pixels wide is still a fair target. */
function Picking({ layout, faded, onPicker }: SceneProps) {
  const { camera, gl } = useThree()
  useEffect(() => {
    const out = new THREE.Vector3()
    onPicker((x, y) => {
      const rect = gl.domElement.getBoundingClientRect()
      let best: string | null = null
      let score = 1
      let near = Infinity
      for (const body of layout.bodies.values()) {
        if (faded.has(body.id)) continue
        const at = screenPosition(body, camera, rect.width, rect.height, out)
        if (at.depth <= 0) continue
        const reach = Math.max(at.radius * 1.35, 11)
        const value = Math.hypot(at.x - (x - rect.left), at.y - (y - rect.top)) / reach
        if (value < 1 && (value < score - 0.25 || (value < score + 0.25 && at.depth < near))) {
          best = body.id
          score = value
          near = at.depth
        }
      }
      return best
    })
    return () => onPicker(null)
  }, [layout, faded, camera, gl, onPicker])
  return null
}

const move = (element: HTMLElement, x: number, y: number) => { element.style.transform = `translate(${Math.round(x)}px, ${Math.round(y)}px)` }
const reveal = (element: HTMLElement, show: boolean) => { element.style.visibility = show ? 'visible' : 'hidden' }

/** Puts each label the page rendered over its body, dropping the ones that would cover a more important one. */
function Labels({ layout, labels, faded, focus, covered }: SceneProps) {
  const { size, camera, invalidate } = useThree()
  const out = useMemo(() => new THREE.Vector3(), [])
  // Labels arrive after the frame that changed them; draw once more for them.
  useEffect(() => {
    const host = labels.current
    if (!host) return
    const watcher = new MutationObserver(records => { if (records.some(r => r.type === 'childList')) invalidate() })
    watcher.observe(host, { childList: true })
    invalidate()
    return () => watcher.disconnect()
  }, [labels, invalidate, faded, focus])
  useFrame(() => {
    const host = labels.current
    if (!host) return
    camera.updateMatrixWorld()
    const taken: [number, number, number, number][] = []
    // The page renders them most important first.
    for (const element of host.children as HTMLCollectionOf<HTMLElement>) {
      const body = layout.bodies.get(element.dataset.id!)
      if (!body) continue
      const at = screenPosition(body, camera, size.width, size.height, out)
      const forced = element.dataset.forced === 'true'
      let show = at.depth > 0 && at.x > 0 && at.x < size.width && at.y > 0 && at.y < size.height &&
        (forced || (!faded.has(body.id) && at.radius >= Number(element.dataset.min)))
      if (show) {
        const width = element.offsetWidth
        const height = element.offsetHeight
        const left = Math.min(Math.max(at.x - width / 2, 4), size.width - width - 4)
        const top = at.y + Math.min(at.radius, 60) + 4
        const box: [number, number, number, number] = [left, top, left + width, top + height]
        // Nothing is named under the card or behind the filters.
        const free = box[2] < size.width - covered.side && box[3] < size.height - covered.bottom + 24
        show = forced || (free && !taken.some(t => box[0] < t[2] && box[2] > t[0] && box[1] < t[3] && box[3] > t[1]))
        if (show) {
          taken.push(box)
          move(element, left, top)
        }
      }
      reveal(element, show)
    }
  })
  return null
}

/** How often the beat of running bodies is drawn, and for how long after the person was last here. */
const BEAT_MS = 80
const AWAKE_MS = 20_000

/** Redraws for the running bodies' beat, only while the person is looking and has lately moved. */
function Pulse({ model, still }: SceneProps) {
  const { invalidate, gl } = useThree()
  const beating = !still && model.nodes.some(n => n.state === 'running')
  useEffect(() => {
    if (!beating) return
    let seen = true
    let touched = Date.now()
    const watcher = typeof IntersectionObserver === 'undefined' ? null
      : new IntersectionObserver(entries => { seen = entries[0]!.isIntersecting })
    watcher?.observe(gl.domElement)
    const touch = () => { touched = Date.now() }
    window.addEventListener('pointermove', touch)
    window.addEventListener('keydown', touch)
    const timer = window.setInterval(() => {
      if (seen && !document.hidden && document.hasFocus() && Date.now() - touched < AWAKE_MS) invalidate()
    }, BEAT_MS)
    return () => {
      window.clearInterval(timer)
      watcher?.disconnect()
      window.removeEventListener('pointermove', touch)
      window.removeEventListener('keydown', touch)
    }
  }, [beating, invalidate, gl])
  return null
}
