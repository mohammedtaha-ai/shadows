// @vitest-environment happy-dom
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, it, vi } from 'vitest'
import { typeInto } from '@/test/test-app'
import { useUnsent } from './unsent'

function Box() {
  const [value, set] = useUnsent('thread.full', 'text')
  return <input value={value} onChange={event => set(event.target.value)} />
}

it('keeps what is typed when the browser has no room left to store it', () => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })
  localStorage.setItem('shadows.unsent.thread.full.text', 'h')
  vi.spyOn(localStorage, 'setItem').mockImplementation(() => { throw new DOMException('full', 'QuotaExceededError') })
  const element = document.body.appendChild(document.createElement('div'))
  const root = createRoot(element)
  act(() => root.render(<Box />))
  typeInto(element.querySelector('input')!, 'hello')
  expect(element.querySelector('input')!.value).toBe('hello')
  act(() => root.unmount())
  vi.restoreAllMocks()
  localStorage.clear()
})
