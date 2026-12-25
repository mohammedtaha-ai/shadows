// @vitest-environment happy-dom
import { createMemoryHistory, createRootRoute, createRouter, RouterProvider } from '@tanstack/react-router'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, it } from 'vitest'
import { ReplyText } from './reply-text'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const REPLY = [
  'It waits [here](/projects/p1/threads/t1#permission-r1).',
  'Not [this](https://example.com/projects/p1) or [this](/api/projects).',
].join('\n\n')

it('a link to a page opens it in the app, and no other address does', async () => {
  const history = createMemoryHistory({ initialEntries: ['/'] })
  const routeTree = createRootRoute({ component: () => <ReplyText text={REPLY} />, notFoundComponent: () => null })
  const router = createRouter({ routeTree, history })
  const container = document.body.appendChild(document.createElement('div'))
  const root = createRoot(container)
  // eslint-disable-next-line @typescript-eslint/no-explicit-any -- a router of its own, not the app's registered one
  await act(async () => root.render(<RouterProvider router={router as any} />))
  const links = [...container.querySelectorAll('a')]
  expect(links.map(link => link.textContent)).toEqual(['here'])
  await act(async () => links[0]!.click())
  expect(history.location.href).toBe('/projects/p1/threads/t1#permission-r1')
  act(() => root.unmount())
  container.remove()
})
