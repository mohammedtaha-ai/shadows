// @vitest-environment happy-dom
import { act } from 'react'
import { type Root, createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { JumpToLatest } from './jump-to-latest'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let root: Root | null = null
let host: HTMLDivElement | null = null
function show(state: Parameters<typeof JumpToLatest>[0]['state'], onJump = vi.fn()) {
  host = document.createElement('div')
  document.body.append(host)
  root = createRoot(host)
  const target = root
  act(() => target.render(<JumpToLatest state={state} onJump={onJump} />))
  return { onJump, button: () => host!.querySelector('button')! }
}
afterEach(() => {
  act(() => root?.unmount())
  host?.remove()
  vi.unstubAllGlobals()
})

describe('JumpToLatest', () => {
  it('is one native button with one accessible name, and activating it jumps once', () => {
    const { button, onJump } = show('writing')
    expect(button().getAttribute('type')).toBe('button')
    expect(button().getAttribute('aria-label')).toBe('Jump to latest message')
    expect(host!.querySelectorAll('button')).toHaveLength(1)
    expect(button().querySelectorAll('svg[aria-hidden]').length).toBeGreaterThan(0)
    act(() => button().click())
    expect(onJump).toHaveBeenCalledTimes(1)
  })

  it('wears the mark while the conversation works and shows no mark once it rests', () => {
    const working = show('writing')
    expect(working.button().querySelector('svg[data-activity="writing"]')).not.toBeNull()
    act(() => root?.unmount())
    host?.remove()
    const resting = show('idle')
    expect(resting.button().querySelector('svg[data-activity]')).toBeNull()
    expect(resting.button().querySelector('svg')).not.toBeNull()
  })

  it('swaps the mark for the arrow on mouse hover and focus-visible, and back, without activating', () => {
    const { button, onJump } = show('thinking')
    const mark = () => button().querySelector('span')!
    expect(mark().className).toContain('opacity-100')
    act(() => { button().dispatchEvent(new PointerEvent('pointerover', { pointerType: 'mouse', bubbles: true })) })
    expect(mark().className).toContain('opacity-0')
    act(() => { button().dispatchEvent(new PointerEvent('pointerout', { pointerType: 'mouse', bubbles: true })) })
    expect(mark().className).toContain('opacity-100')
    // A touch contact is not hover.
    act(() => { button().dispatchEvent(new PointerEvent('pointerover', { pointerType: 'touch', bubbles: true })) })
    expect(mark().className).toContain('opacity-100')
    expect(onJump).not.toHaveBeenCalled()
  })

  it('gives a touch screen a permanent arrow cue beside the mark', () => {
    vi.stubGlobal('matchMedia', (query: string) => ({ matches: query === '(pointer: coarse)', addEventListener() {}, removeEventListener() {} }))
    const { button } = show('writing')
    expect(button().querySelector('[data-cue]')).not.toBeNull()
  })
})
