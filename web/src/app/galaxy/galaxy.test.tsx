// @vitest-environment happy-dom
import { afterEach, expect, it } from 'vitest'
import { act } from 'react'
import { answers } from '@/test/fake-daemon'
import { galaxyFixture } from '@/test/galaxy-fixture'
import { startApp, until, type TestApp } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null })

it('lists the project, and a picked task opens its page', async () => {
  app = await startApp('/projects/p1/galaxy?view=list', { ...answers(), 'GET /api/projects/p1/galaxy': galaxyFixture() })
  await until(() => app!.button('Unfold خطة استقبال البلاغ') !== undefined)
  act(() => app!.button('Unfold خطة استقبال البلاغ')!.click())
  const task = [...app.container.querySelectorAll<HTMLButtonElement>('[aria-label="Project outline"] button')]
    .find(b => b.textContent?.startsWith('Add the HTTP route'))!
  act(() => task.click())
  await until(() => document.querySelector('[aria-label="Open Add the HTTP route"]') !== null)
  expect(document.querySelector('[aria-label="Open Add the HTTP route"]')!.getAttribute('href'))
    .toBe('/projects/p1/workflows/W0/versions/1/tasks/5')
})

// happy-dom has no WebGL, so this is what a person without it sees.
it('draws the project in 2D without WebGL', async () => {
  app = await startApp('/projects/p1/galaxy', { ...answers(), 'GET /api/projects/p1/galaxy': galaxyFixture() })
  await until(() => app!.text().includes('This browser cannot draw in 3D'))
  expect(app!.button('3D')).toBeUndefined()
})
