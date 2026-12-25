// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it, vi } from 'vitest'
import type { EnvironmentView } from '@/api/environment'
import { answers, noEnvironment } from '@/test/fake-daemon'
import { startApp, type TestApp, until } from '@/test/test-app'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined; vi.restoreAllMocks() })

const ENVIRONMENT = '/api/projects/p1/environment'
const waiting = (script: string, digest: string): EnvironmentView => ({
  ...noEnvironment, revision: 4, source: 'saved', content: { ...noEnvironment.content, setup: { linux: null, macos: null, windows: script } },
  setup_waits: { digest, conversation: 't1', since: '2026-12-01T10:00:00Z' },
})

async function open(run?: () => { answer: Response; next?: EnvironmentView }) {
  let view = waiting('npm ci', 'first')
  app = await startApp('/projects/p1/settings?section=environment', {
    ...answers(),
    [`GET ${ENVIRONMENT}`]: () => Response.json(view),
    [`PUT ${ENVIRONMENT}`]: async (request: Request) => {
      const { content } = await request.json() as { content: EnvironmentView['content'] }
      view = { ...noEnvironment, revision: 5, source: 'saved', content }
      return Response.json(view)
    },
    [`POST ${ENVIRONMENT}/runs/setup`]: () => {
      const { answer, next } = run?.() ?? { answer: Response.json({ id: 'setup', state: 'running' }), next: { ...view, setup_waits: undefined } }
      if (next !== undefined) view = next
      return answer
    },
  })
  await until(() => card() !== null)
  return app
}
const card = () => document.querySelector('section[aria-labelledby="setup-waits"]')

it('runs the script that was read, by its digest', async () => {
  const page = await open()
  expect(card()!.querySelector('pre')!.textContent).toBe('npm ci')
  expect(card()!.querySelector('a')!.getAttribute('href')).toContain('/projects/p1/threads/t1')
  act(() => page.button('Run it once')!.click())
  await until(() => card() === null)
  expect(page.bodies).toEqual([{ restart: false, setup_digest: 'first' }])
  expect(page.text()).toContain('Started.')
})

it('shows the other script when an agent wrote one meanwhile', async () => {
  const page = await open(() => ({
    answer: Response.json({ code: 'REVISION_CONFLICT', message: 'the script is another by now' }, { status: 409 }), next: waiting('npm ci && node x.js', 'second'),
  }))
  act(() => page.button('Run it once')!.click())
  await until(() => card()!.querySelector('pre')!.textContent === 'npm ci && node x.js')
  expect(card()!.querySelector('[role="alert"]')).not.toBeNull()
})

it('clears it and keeps the rest', async () => {
  const page = await open()
  act(() => page.button('Clear it')!.click())
  await until(() => card() === null)
  expect(page.bodies).toEqual([{
    command_id: expect.any(String), expected_revision: 4, content: noEnvironment.content,
  }])
})
