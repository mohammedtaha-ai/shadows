// @vitest-environment happy-dom
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { ActivityStudio } from './activity-studio'

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
let host: HTMLDivElement
let root: Root
let frames: Map<number, FrameRequestCallback>
let nextFrame = 0
beforeEach(() => {
  host = document.createElement('div')
  document.body.append(host)
  root = createRoot(host)
  frames = new Map()
  vi.spyOn(globalThis, 'requestAnimationFrame').mockImplementation((cb) => { frames.set(++nextFrame, cb); return nextFrame })
  vi.spyOn(globalThis, 'cancelAnimationFrame').mockImplementation((id) => { frames.delete(id) })
  const fetch = vi.fn()
  vi.stubGlobal('fetch', fetch)
  vi.stubGlobal('matchMedia', vi.fn().mockReturnValue({ matches: false, addEventListener: vi.fn(), removeEventListener: vi.fn() }))
})
afterEach(() => { act(() => root.unmount()); host.remove(); vi.restoreAllMocks(); vi.unstubAllGlobals() })

const button = (name: string) => [...host.querySelectorAll('button')].find((b) => b.textContent === name || b.getAttribute('aria-label') === name)!
const range = () => host.querySelector<HTMLInputElement>('input[type="range"]')!
const svg = () => host.querySelector('section svg')!
const press = (el: Element, key: string) => act(() => { el.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true })) })
const tick = (ms: number) => act(() => {
  const [id, cb] = [...frames.entries()].at(-1) ?? []
  if (id !== undefined) frames.delete(id)
  cb?.(performance.now() + ms)
})

it('plays a selected state without auto-advancing', () => {
  act(() => root.render(<ActivityStudio />))
  const speed = button('Speed')
  expect(speed.textContent).toBe('1.25×')
  const seen: string[] = []
  for (let i = 0; i < 4; i += 1) { act(() => speed.click()); seen.push(speed.textContent!) }
  expect(seen).toEqual(['1.5×', '2×', '1×', '1.25×'])
  expect(svg().getAttribute('data-activity')).toBe('thinking')
  act(() => button('الكتابة').click())
  expect(svg().getAttribute('data-activity')).toBe('writing')
  for (let i = 0; i < 20; i += 1) tick(800)
  expect(svg().getAttribute('data-activity')).toBe('writing')
  expect(button('الكتابة').getAttribute('aria-pressed')).toBe('true')
})

it('keeps its progress on pause and speed change, resets on replay and pauses on seek', () => {
  act(() => root.render(<ActivityStudio />))
  tick(1000)
  const moved = range().value
  expect(Number(moved)).toBeGreaterThan(0)
  act(() => button('Pause').click())
  const held = range().value
  tick(1000)
  expect(range().value).toBe(held)
  act(() => button('Speed').click())
  expect(range().value).toBe(held)
  act(() => button('Replay').click())
  expect(range().value).toBe('0')
  expect(button('Pause')).toBeDefined()
  const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!
  act(() => { set.call(range(), '400'); range().dispatchEvent(new Event('input', { bubbles: true })) })
  expect(range().value).toBe('400')
  expect(button('Play')).toBeDefined()
})

it('shows the 33 px size, selects all seven poses from the keyboard and calls no API', () => {
  act(() => root.render(<ActivityStudio />))
  act(() => button('33 px').click())
  expect(svg().getAttribute('width')).toBe('33')
  const seen = new Set<string>()
  for (let i = 0; i < 7; i += 1) {
    seen.add(svg().getAttribute('data-activity')!)
    press(host.querySelector('nav [aria-pressed="true"]')!, 'ArrowRight')
  }
  expect([...seen].sort()).toEqual(['completed', 'error', 'idle', 'thinking', 'tool', 'waiting', 'writing'].sort())
  expect(fetch).not.toHaveBeenCalled()
})

it('starts paused on a readable pose when motion is reduced', () => {
  vi.stubGlobal('matchMedia', vi.fn().mockReturnValue({ matches: true, addEventListener: vi.fn(), removeEventListener: vi.fn() }))
  act(() => root.render(<ActivityStudio />))
  expect(button('Play')).toBeDefined()
  expect(range().value).toBe('500')
})
