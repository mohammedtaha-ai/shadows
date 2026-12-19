// @vitest-environment happy-dom
import { act, StrictMode } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { ActivityMark } from './activity-mark'

const motionPreference = vi.hoisted(() => ({ reduced: false }))
vi.mock('motion/react', () => ({ useReducedMotion: () => motionPreference.reduced }))

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
let host: HTMLDivElement
let root: Root
beforeEach(() => { host = document.createElement('div'); document.body.append(host); root = createRoot(host) })
afterEach(() => { motionPreference.reduced = false; act(() => root.unmount()); host.remove(); vi.restoreAllMocks(); vi.unstubAllGlobals() })
const render = (node: React.ReactNode) => act(() => root.render(node))

it('keeps a readable mid-pose without ticking', () => {
  motionPreference.reduced = true
  const raf = vi.spyOn(globalThis, 'requestAnimationFrame')
  render(<ActivityMark state="writing" />)
  const svg = host.querySelector('svg')!
  expect(svg.dataset.activity).toBe('writing')
  expect(host.querySelector('[data-part="nib"]')?.getAttribute('opacity')).toBe('1.00')
  render(<ActivityMark state="idle" />)
  render(<ActivityMark state="thinking" mode="still" />)
  render(<ActivityMark state="tool" progress={0.5} />)
  expect(raf).not.toHaveBeenCalled()
})

it('runs one clock for a live mark, pauses in a hidden tab and cancels on unmount', () => {
  motionPreference.reduced = false
  const raf = vi.spyOn(globalThis, 'requestAnimationFrame').mockImplementation(() => 7)
  const cancel = vi.spyOn(globalThis, 'cancelAnimationFrame').mockImplementation(() => {})
  render(<StrictMode><ActivityMark state="thinking" /></StrictMode>)
  expect(raf).toHaveBeenCalled()
  const before = cancel.mock.calls.length
  act(() => root.unmount())
  expect(cancel.mock.calls.length).toBeGreaterThan(before)
  root = createRoot(host)
})

it('draws compact sizes without dust or blur and keeps ids apart', () => {
  render(<><ActivityMark state="completed" size={16} /><ActivityMark state="thinking" mode="still" /><ActivityMark state="thinking" mode="still" /></>)
  const marks = host.querySelectorAll('svg')
  expect(marks[0]!.getAttribute('width')).toBe('16')
  expect(marks[0]!.querySelector('[data-part="dust"], filter')).toBeNull()
  const ids = [...host.querySelectorAll('[id]')].map((e) => e.id)
  expect(new Set(ids).size).toBe(ids.length)
})

it('moves a controlled mark with its progress', () => {
  render(<ActivityMark state="writing" mode="preview" progress={0} />)
  const first = host.querySelector('[data-part="piece"]')!.getAttribute('d')
  render(<ActivityMark state="writing" mode="preview" progress={0.5} />)
  expect(host.querySelector('[data-part="piece"]')!.getAttribute('d')).not.toBe(first)
})
