// @vitest-environment happy-dom
import { act, StrictMode } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, expect, it } from 'vitest'
import { ActivityPresenceProvider, usePublishActivity, useRowActivity } from './activity-presence'
import type { ActivityState } from './activity-motion'

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
let host: HTMLDivElement
let root: Root
beforeEach(() => { host = document.createElement('div'); document.body.append(host); root = createRoot(host) })
afterEach(() => { act(() => root.unmount()); host.remove() })

function Publisher({ project = 'p1', thread, state }: { project?: string; thread: string; state: ActivityState }) {
  usePublishActivity(project, thread, state)
  return null
}
function Row({ project = 'p1', thread }: { project?: string; thread: string }) {
  return <span data-row={`${project}/${thread}`}>{useRowActivity(project, thread) ?? 'none'}</span>
}
const row = (id: string) => {
  const text = host.querySelector(`[data-row="${id}"]`)?.textContent
  return text === 'none' ? null : text
}
const render = (publishers: React.ReactNode) => act(() => root.render(
  <StrictMode><ActivityPresenceProvider>{publishers}<Row thread="A" /><Row thread="B" /><Row project="p2" thread="A" /></ActivityPresenceProvider></StrictMode>))

it('ignores cleanup from the previous publisher', () => {
  render(<Publisher thread="A" state="thinking" />)
  expect(row('p1/A')).toBe('thinking')
  render(<><Publisher thread="A" state="thinking" /><Publisher thread="B" state="writing" /></>)
  render(<Publisher thread="B" state="writing" />)
  expect(row('p1/B')).toBe('writing')
  expect(row('p1/A')).toBeNull()
})

it('keeps the same thread of another project apart and clears on the last unmount', () => {
  render(<Publisher thread="A" state="tool" />)
  expect(row('p2/A')).toBeNull()
  render(<Publisher project="p2" thread="A" state="waiting" />)
  expect(row('p2/A')).toBe('waiting')
  expect(row('p1/A')).toBeNull()
  render(null)
  expect(row('p2/A')).toBeNull()
})

it('a second publisher for the same thread is not cleared by the first one leaving', () => {
  render(<><Publisher thread="A" state="thinking" /><Publisher thread="A" state="writing" /></>)
  render(<Publisher thread="A" state="writing" />)
  expect(row('p1/A')).toBe('writing')
})
